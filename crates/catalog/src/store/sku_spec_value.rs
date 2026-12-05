use sea_orm::ActiveValue::Set;
use sea_orm::{ColumnTrait, ConnectionTrait, EntityTrait, QueryFilter};
use uuid::Uuid;

use crate::model::prelude::SkuSpecValues;
use crate::model::sku_spec_values::{ActiveModel, Column, Model};
use crate::store::error::StoreError;

#[derive(Debug)]
pub struct NewSkuSpecValue {
    pub sku_id: Uuid,
    pub spec_group_id: Uuid,
    pub spec_value_id: Uuid,
}

pub async fn create_many<C: ConnectionTrait>(
    db: &C,
    values: Vec<NewSkuSpecValue>,
) -> Result<(), StoreError> {
    if values.is_empty() {
        return Ok(());
    }

    let models = values
        .into_iter()
        .map(|value| ActiveModel {
            sku_id: Set(value.sku_id),
            spec_group_id: Set(value.spec_group_id),
            spec_value_id: Set(value.spec_value_id),
            ..Default::default()
        })
        .collect::<Vec<_>>();

    SkuSpecValues::insert_many(models).exec(db).await?;
    Ok(())
}

pub async fn find_by_sku_ids<C: ConnectionTrait>(
    db: &C,
    sku_ids: &[Uuid],
) -> Result<Vec<Model>, StoreError> {
    if sku_ids.is_empty() {
        return Ok(Vec::new());
    }
    Ok(SkuSpecValues::find()
        .filter(Column::SkuId.is_in(sku_ids.iter().copied()))
        .all(db)
        .await?)
}
