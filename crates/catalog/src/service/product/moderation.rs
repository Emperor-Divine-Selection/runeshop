use sea_orm::{DatabaseConnection, TransactionTrait};
use uuid::Uuid;

use crate::model::sea_orm_active_enums::ProductStatus;
use crate::service::error::ServiceError;
use crate::store::product;
use crate::store::product_moderation::{self, NewModerationLog};

use super::MAX_MODERATION_REASON_CHARS;
use super::read::get_operator_product;
use super::support::{ensure_not_archived, parse_uuid};
use super::types::ProductDetail;

pub async fn force_off_shelf_product(
    db: &DatabaseConnection,
    raw_product_id: &str,
    operator_id: Uuid,
    reason: &str,
) -> Result<ProductDetail, ServiceError> {
    let product_id = parse_uuid(raw_product_id, "商品编号")?;
    let reason = normalize_moderation_reason(reason)?;
    let txn = db.begin().await?;

    let product = product::find_by_id(&txn, product_id)
        .await?
        .ok_or_else(|| ServiceError::StateChanged("商品不存在".to_owned()))?;
    ensure_not_archived(&product)?;
    if product.status != ProductStatus::OnSale {
        return Err(ServiceError::StateChanged("商品不在售".to_owned()));
    }

    product::force_off_shelf(&txn, product_id, operator_id, reason.clone())
        .await?
        .ok_or_else(|| ServiceError::StateChanged("商品不存在".to_owned()))?;

    product_moderation::create(
        &txn,
        NewModerationLog {
            id: Uuid::now_v7(),
            product_id,
            shop_id: product.shop_id,
            operator_id,
            action: "force_off_shelf".to_owned(),
            reason: Some(reason),
        },
    )
    .await?;

    txn.commit().await?;
    get_operator_product(db, &product_id.to_string()).await
}

pub async fn allow_publish_product(
    db: &DatabaseConnection,
    raw_product_id: &str,
    operator_id: Uuid,
) -> Result<ProductDetail, ServiceError> {
    let product_id = parse_uuid(raw_product_id, "商品编号")?;
    let txn = db.begin().await?;

    let product = product::find_by_id(&txn, product_id)
        .await?
        .ok_or_else(|| ServiceError::StateChanged("商品不存在".to_owned()))?;
    ensure_not_archived(&product)?;
    if product.forced_off_shelf_at.is_none() {
        return Err(ServiceError::StateChanged("商品没有被强制下架".to_owned()));
    }

    product::allow_publish(&txn, product_id)
        .await?
        .ok_or_else(|| ServiceError::StateChanged("商品不存在".to_owned()))?;

    product_moderation::create(
        &txn,
        NewModerationLog {
            id: Uuid::now_v7(),
            product_id,
            shop_id: product.shop_id,
            operator_id,
            action: "allow_publish".to_owned(),
            reason: None,
        },
    )
    .await?;

    txn.commit().await?;
    get_operator_product(db, &product_id.to_string()).await
}

#[derive(Debug)]
pub struct ModerationLogPage {
    pub items: Vec<crate::model::product_moderation_logs::Model>,
    pub total: u64,
    pub page: u32,
    pub page_size: u32,
}

pub async fn list_moderation_logs(
    db: &DatabaseConnection,
    raw_product_id: &str,
    page: u32,
    page_size: u32,
) -> Result<ModerationLogPage, ServiceError> {
    let product_id = parse_uuid(raw_product_id, "商品编号")?;
    let page = page.max(1);
    let page_size = page_size.clamp(1, 100);

    product::find_by_id(db, product_id)
        .await?
        .ok_or_else(|| ServiceError::StateChanged("商品不存在".to_owned()))?;

    let (items, total) =
        product_moderation::list_page(db, product_id, page as u64, page_size as u64).await?;

    Ok(ModerationLogPage {
        items,
        total,
        page,
        page_size,
    })
}

fn normalize_moderation_reason(raw: &str) -> Result<String, ServiceError> {
    let reason = raw.trim();
    let length = reason.chars().count();

    if !(2..=MAX_MODERATION_REASON_CHARS).contains(&length) {
        return Err(ServiceError::InvalidParams(format!(
            "强制下架原因长度必须在 2–{MAX_MODERATION_REASON_CHARS} 个字符之间"
        )));
    }

    Ok(reason.to_owned())
}
