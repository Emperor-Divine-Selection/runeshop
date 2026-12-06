use sea_orm::ActiveValue::Set;
use sea_orm::{ColumnTrait, ConnectionTrait, EntityTrait, QueryFilter, QueryOrder};
use uuid::Uuid;

use crate::model::prelude::ProductImages;
use crate::model::product_images::{ActiveModel, Column, Model};
use crate::store::error::StoreError;

#[derive(Debug)]
pub struct NewProductImage {
    pub id: Uuid,
    pub product_id: Uuid,
    pub image_key: String,
    pub sort_order: i32,
    pub is_cover: bool,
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
