use sea_orm::ActiveValue::Set;
use sea_orm::{ColumnTrait, ConnectionTrait, EntityTrait, PaginatorTrait, QueryFilter};
use uuid::Uuid;

use crate::model::prelude::ProductSkus;
use crate::model::product_skus::{ActiveModel, Column};
use crate::model::sea_orm_active_enums::SkuStatus;
use crate::store::error::StoreError;

#[derive(Debug)]
pub struct NewProductSku {
    pub id: Uuid,
    pub product_id: Uuid,
    pub sku_code: Option<String>,
    pub spec_signature: String,
    pub price_cents: i32,
    pub original_price_cents: Option<i32>,
    pub status: SkuStatus,
}

pub async fn create_many<C: ConnectionTrait>(
    db: &C,
    skus: Vec<NewProductSku>,
) -> Result<(), StoreError> {
    if skus.is_empty() {
        return Ok(());
    }

    let models = skus
        .into_iter()
        .map(|sku| ActiveModel {
            id: Set(sku.id),
            product_id: Set(sku.product_id),
            sku_code: Set(sku.sku_code),
            spec_signature: Set(sku.spec_signature),
            price_cents: Set(sku.price_cents),
            original_price_cents: Set(sku.original_price_cents),
            status: Set(sku.status),
            ..Default::default()
        })
        .collect::<Vec<_>>();

    ProductSkus::insert_many(models).exec(db).await?;
    Ok(())
}

pub async fn count_by_product<C: ConnectionTrait>(
    db: &C,
    product_id: Uuid,
) -> Result<u64, StoreError> {
    Ok(ProductSkus::find()
        .filter(Column::ProductId.eq(product_id))
        .count(db)
        .await?)
}
