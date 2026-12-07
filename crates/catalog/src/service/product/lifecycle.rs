use sea_orm::{DatabaseConnection, TransactionTrait};
use uuid::Uuid;

use crate::model::products::Model;
use crate::model::sea_orm_active_enums::ProductStatus;
use crate::service::error::ServiceError;
use crate::store::product;

use super::read::get_product;
use super::support::{ensure_not_archived, ensure_not_forced_off_shelf, parse_uuid};
use super::types::ProductDetail;
use super::validate::validate_publishable;

pub async fn archive_product(
    db: &DatabaseConnection,
    shop_id: Uuid,
    raw_product_id: &str,
) -> Result<ProductDetail, ServiceError> {
    let product_id = parse_uuid(raw_product_id, "商品编号")?;
    let product = product::find_by_id_and_shop(db, product_id, shop_id)
        .await?
        .ok_or_else(|| ServiceError::StateChanged("商品不存在".to_owned()))?;

    if product.archived_at.is_none() {
        product::archive(db, product.id)
            .await?
            .ok_or_else(|| ServiceError::StateChanged("商品不存在".to_owned()))?;
    }

    get_product(db, shop_id, &product_id.to_string()).await
}

pub async fn restore_product(
    db: &DatabaseConnection,
    shop_id: Uuid,
    raw_product_id: &str,
) -> Result<ProductDetail, ServiceError> {
    let product_id = parse_uuid(raw_product_id, "商品编号")?;
    let product = product::find_by_id_and_shop(db, product_id, shop_id)
        .await?
        .ok_or_else(|| ServiceError::StateChanged("商品不存在".to_owned()))?;

    if product.archived_at.is_some() {
        product::restore(db, product.id)
            .await?
            .ok_or_else(|| ServiceError::StateChanged("商品不存在".to_owned()))?;
    }

    get_product(db, shop_id, &product_id.to_string()).await
}

pub async fn publish_product(
    db: &DatabaseConnection,
    shop_id: Uuid,
    raw_product_id: &str,
) -> Result<Model, ServiceError> {
    let product_id = parse_uuid(raw_product_id, "商品编号")?;
    let txn = db.begin().await?;

    let product = product::find_by_id_and_shop_for_update(&txn, product_id, shop_id)
        .await?
        .ok_or_else(|| ServiceError::StateChanged("商品不存在".to_owned()))?;
    ensure_not_archived(&product)?;
    ensure_not_forced_off_shelf(&product)?;

    if product.status == ProductStatus::OnSale {
        txn.commit().await?;
        return Ok(product);
    }

    validate_publishable(&txn, &product).await?;
    let product = product::update_status(&txn, product.id, ProductStatus::OnSale).await?;
    txn.commit().await?;
    Ok(product)
}

pub async fn off_shelf_product(
    db: &DatabaseConnection,
    shop_id: Uuid,
    raw_product_id: &str,
) -> Result<Model, ServiceError> {
    let product_id = parse_uuid(raw_product_id, "商品编号")?;
    let txn = db.begin().await?;

    let product = product::find_by_id_and_shop_for_update(&txn, product_id, shop_id)
        .await?
        .ok_or_else(|| ServiceError::StateChanged("商品不存在".to_owned()))?;
    ensure_not_archived(&product)?;

    match product.status {
        ProductStatus::Draft => {
            return Err(ServiceError::StateChanged("商品还没上架".to_owned()));
        }
        ProductStatus::OffShelf => {
            txn.commit().await?;
            return Ok(product);
        }
        ProductStatus::OnSale => {}
    }

    let product = product::update_status(&txn, product.id, ProductStatus::OffShelf).await?;
    txn.commit().await?;
    Ok(product)
}
