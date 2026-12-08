use sea_orm::{DatabaseConnection, TransactionTrait};
use uuid::Uuid;

use crate::model::products::Model;
use crate::model::sea_orm_active_enums::ProductStatus;
use crate::service::audit::{self, AuditContext};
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
    audit_ctx: &AuditContext,
) -> Result<ProductDetail, ServiceError> {
    let product_id = parse_uuid(raw_product_id, "商品编号")?;
    let txn = db.begin().await?;
    let product = product::find_by_id_and_shop(&txn, product_id, shop_id)
        .await?
        .ok_or_else(|| ServiceError::StateChanged("商品不存在".to_owned()))?;

    if product.archived_at.is_none() {
        product::archive(&txn, product.id)
            .await?
            .ok_or_else(|| ServiceError::StateChanged("商品不存在".to_owned()))?;
        audit::record(
            &txn,
            audit_ctx,
            "merchant.product.archived",
            "product",
            product.id,
            serde_json::json!({
                "shop_id": shop_id,
                "name": product.name,
                "old_status": product_status_label(&product.status),
                "new_status": "off_shelf",
            }),
        )
        .await?;
    }

    txn.commit().await?;
    get_product(db, shop_id, &product_id.to_string()).await
}

pub async fn restore_product(
    db: &DatabaseConnection,
    shop_id: Uuid,
    raw_product_id: &str,
    audit_ctx: &AuditContext,
) -> Result<ProductDetail, ServiceError> {
    let product_id = parse_uuid(raw_product_id, "商品编号")?;
    let txn = db.begin().await?;
    let product = product::find_by_id_and_shop(&txn, product_id, shop_id)
        .await?
        .ok_or_else(|| ServiceError::StateChanged("商品不存在".to_owned()))?;

    if product.archived_at.is_some() {
        product::restore(&txn, product.id)
            .await?
            .ok_or_else(|| ServiceError::StateChanged("商品不存在".to_owned()))?;
        audit::record(
            &txn,
            audit_ctx,
            "merchant.product.restored",
            "product",
            product.id,
            serde_json::json!({
                "shop_id": shop_id,
                "name": product.name,
                "status": product_status_label(&product.status),
            }),
        )
        .await?;
    }

    txn.commit().await?;
    get_product(db, shop_id, &product_id.to_string()).await
}

pub async fn publish_product(
    db: &DatabaseConnection,
    shop_id: Uuid,
    raw_product_id: &str,
    audit_ctx: &AuditContext,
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

    let old_status = product.status.clone();
    validate_publishable(&txn, &product).await?;
    let product = product::update_status(&txn, product.id, ProductStatus::OnSale).await?;
    audit::record(
        &txn,
        audit_ctx,
        "merchant.product.published",
        "product",
        product.id,
        serde_json::json!({
            "shop_id": shop_id,
            "name": &product.name,
            "old_status": product_status_label(&old_status),
            "new_status": "on_sale",
        }),
    )
    .await?;
    txn.commit().await?;
    Ok(product)
}

pub async fn off_shelf_product(
    db: &DatabaseConnection,
    shop_id: Uuid,
    raw_product_id: &str,
    audit_ctx: &AuditContext,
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
    audit::record(
        &txn,
        audit_ctx,
        "merchant.product.off_shelved",
        "product",
        product.id,
        serde_json::json!({
            "shop_id": shop_id,
            "name": &product.name,
            "old_status": "on_sale",
            "new_status": "off_shelf",
        }),
    )
    .await?;
    txn.commit().await?;
    Ok(product)
}

fn product_status_label(status: &ProductStatus) -> &'static str {
    match status {
        ProductStatus::Draft => "draft",
        ProductStatus::OnSale => "on_sale",
        ProductStatus::OffShelf => "off_shelf",
    }
}
