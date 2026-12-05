use sea_orm::ActiveValue::Set;
use sea_orm::{ConnectionTrait, EntityTrait};
use uuid::Uuid;

use crate::model::prelude::SkuSpecValues;
use crate::model::sku_spec_values::ActiveModel;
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
