use sea_orm::ActiveValue::Set;
use sea_orm::sea_query::Expr;
use sea_orm::{ColumnTrait, ConnectionTrait, EntityTrait, QueryFilter, QueryOrder, QuerySelect};
use uuid::Uuid;

use crate::model::prelude::{ProductImages, Products};
use crate::model::product_images::{ActiveModel, Column, Model};
use crate::model::products::Column as ProductColumn;
use crate::store::error::StoreError;

#[derive(Debug)]
pub struct NewProductImage {
    pub id: Uuid,
    pub product_id: Uuid,
    pub image_key: String,
    pub sort_order: i32,
    pub is_cover: bool,
    pub size_bytes: i64,
}

pub async fn create_many<C: ConnectionTrait>(
    db: &C,
    images: Vec<NewProductImage>,
) -> Result<(), StoreError> {
    if images.is_empty() {
        return Ok(());
    }

    let models = images
        .into_iter()
        .map(|image| ActiveModel {
            id: Set(image.id),
            product_id: Set(image.product_id),
            image_key: Set(image.image_key),
            sort_order: Set(image.sort_order),
            is_cover: Set(image.is_cover),
            size_bytes: Set(image.size_bytes),
            ..Default::default()
        })
        .collect::<Vec<_>>();

    ProductImages::insert_many(models).exec(db).await?;
    Ok(())
}

pub async fn find_by_product<C: ConnectionTrait>(
    db: &C,
    product_id: Uuid,
) -> Result<Vec<Model>, StoreError> {
    Ok(ProductImages::find()
        .filter(Column::ProductId.eq(product_id))
        .order_by_asc(Column::SortOrder)
        .all(db)
        .await?)
}

pub async fn find_covers_by_product_ids<C: ConnectionTrait>(
    db: &C,
    product_ids: &[Uuid],
) -> Result<Vec<Model>, StoreError> {
    if product_ids.is_empty() {
        return Ok(Vec::new());
    }
    Ok(ProductImages::find()
        .filter(Column::ProductId.is_in(product_ids.iter().copied()))
        .filter(Column::IsCover.eq(true))
        .all(db)
        .await?)
}

pub async fn delete_by_product<C: ConnectionTrait>(
    db: &C,
    product_id: Uuid,
) -> Result<u64, StoreError> {
    let result = ProductImages::delete_many()
        .filter(Column::ProductId.eq(product_id))
        .exec(db)
        .await?;

    Ok(result.rows_affected)
}

/// 店铺已落库商品图的总字节数。
pub async fn sum_size_by_shop<C: ConnectionTrait>(
    db: &C,
    shop_id: Uuid,
) -> Result<i64, StoreError> {
    let product_ids = Products::find()
        .select_only()
        .column(ProductColumn::Id)
        .filter(ProductColumn::ShopId.eq(shop_id))
        .into_tuple::<Uuid>()
        .all(db)
        .await?;

    if product_ids.is_empty() {
        return Ok(0);
    }

    let total = ProductImages::find()
        .filter(Column::ProductId.is_in(product_ids))
        .select_only()
        .column_as(Expr::cust("COALESCE(SUM(size_bytes), 0)::bigint"), "total")
        .into_tuple::<i64>()
        .one(db)
        .await?;

    Ok(total.unwrap_or(0))
}
