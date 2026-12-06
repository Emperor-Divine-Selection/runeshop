use sea_orm::ActiveValue::Set;
use sea_orm::{ColumnTrait, ConnectionTrait, EntityTrait, QueryFilter};
use uuid::Uuid;

use crate::model::prelude::ProductAttributeValues;
use crate::model::product_attribute_values::{ActiveModel, Column, Model};
use crate::store::error::StoreError;

#[derive(Debug)]
pub struct NewProductAttributeValue {
    pub product_id: Uuid,
    pub attribute_id: Uuid,
    pub option_id: Option<Uuid>,
    pub value_text: Option<String>,
}

pub async fn create_many<C: ConnectionTrait>(
    db: &C,
    values: Vec<NewProductAttributeValue>,
) -> Result<(), StoreError> {
    if values.is_empty() {
        return Ok(());
    }

    let models = values
        .into_iter()
        .map(|value| ActiveModel {
            product_id: Set(value.product_id),
            attribute_id: Set(value.attribute_id),
            option_id: Set(value.option_id),
            value_text: Set(value.value_text),
            ..Default::default()
        })
        .collect::<Vec<_>>();

    ProductAttributeValues::insert_many(models).exec(db).await?;
    Ok(())
}

pub async fn find_by_product<C: ConnectionTrait>(
    db: &C,
    product_id: Uuid,
) -> Result<Vec<Model>, StoreError> {
    Ok(ProductAttributeValues::find()
        .filter(Column::ProductId.eq(product_id))
        .all(db)
        .await?)
}

pub async fn delete_by_product<C: ConnectionTrait>(
    db: &C,
    product_id: Uuid,
) -> Result<u64, StoreError> {
    let result = ProductAttributeValues::delete_many()
        .filter(Column::ProductId.eq(product_id))
        .exec(db)
        .await?;

    Ok(result.rows_affected)
}
