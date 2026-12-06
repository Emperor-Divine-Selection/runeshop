use sea_orm::ActiveValue::Set;
use sea_orm::sea_query::{Expr, ExprTrait};
use sea_orm::{
    ActiveEnum, ColumnTrait, ConnectionTrait, EntityTrait, FromQueryResult, PaginatorTrait,
    QueryFilter, QueryOrder, QuerySelect,
};
use uuid::Uuid;

use crate::model::prelude::ProductSkus;
use crate::model::product_skus::{ActiveModel, Column, Model};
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

pub async fn find_by_id<C: ConnectionTrait>(db: &C, id: Uuid) -> Result<Option<Model>, StoreError> {
    Ok(ProductSkus::find_by_id(id).one(db).await?)
}

pub async fn update_fields<C: ConnectionTrait>(
    db: &C,
    id: Uuid,
    sku_code: Option<String>,
    status: SkuStatus,
) -> Result<Option<Model>, StoreError> {
    let rows = ProductSkus::update_many()
        .col_expr(Column::SkuCode, Expr::value(sku_code))
        .col_expr(Column::Status, Expr::value(status.to_value()))
        .filter(Column::Id.eq(id))
        .exec_with_returning(db)
        .await?;

    Ok(rows.into_iter().next())
}

pub async fn update_price_fields<C: ConnectionTrait>(
    db: &C,
    id: Uuid,
    price_cents: i32,
    original_price_cents: Option<i32>,
) -> Result<Option<Model>, StoreError> {
    let rows = ProductSkus::update_many()
        .col_expr(Column::PriceCents, Expr::value(price_cents))
        .col_expr(
            Column::OriginalPriceCents,
            Expr::value(original_price_cents),
        )
        .filter(Column::Id.eq(id))
        .exec_with_returning(db)
        .await?;

    Ok(rows.into_iter().next())
}

pub async fn delete<C: ConnectionTrait>(db: &C, id: Uuid) -> Result<bool, StoreError> {
    let result = ProductSkus::delete_many()
        .filter(Column::Id.eq(id))
        .exec(db)
        .await?;

    Ok(result.rows_affected > 0)
}

#[derive(Debug, FromQueryResult)]
pub struct SkuAggregate {
    pub product_id: Uuid,
    pub min_price_cents: i32,
    pub max_price_cents: i32,
    pub sku_count: i64,
}

pub async fn aggregate_by_product_ids<C: ConnectionTrait>(
    db: &C,
    product_ids: &[Uuid],
    status: Option<SkuStatus>,
) -> Result<Vec<SkuAggregate>, StoreError> {
    if product_ids.is_empty() {
        return Ok(Vec::new());
    }

    let mut query = ProductSkus::find()
        .select_only()
        .column(Column::ProductId)
        .column_as(Column::PriceCents.min(), "min_price_cents")
        .column_as(Column::PriceCents.max(), "max_price_cents")
        .column_as(Column::Id.count(), "sku_count")
        .filter(Column::ProductId.is_in(product_ids.iter().copied()));

    if let Some(status) = status {
        query = query.filter(Column::Status.eq(status));
    }

    Ok(query
        .group_by(Column::ProductId)
        .into_model::<SkuAggregate>()
        .all(db)
        .await?)
}

pub async fn find_by_product<C: ConnectionTrait>(
    db: &C,
    product_id: Uuid,
    status: Option<SkuStatus>,
) -> Result<Vec<Model>, StoreError> {
    let mut query = ProductSkus::find().filter(Column::ProductId.eq(product_id));
    if let Some(status) = status {
        query = query.filter(Column::Status.eq(status));
    }

    Ok(query
        .order_by_asc(Column::CreatedAt)
        .order_by_asc(Column::Id)
        .all(db)
        .await?)
}
