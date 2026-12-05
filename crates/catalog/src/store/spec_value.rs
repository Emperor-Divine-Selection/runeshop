use sea_orm::{ColumnTrait, ConnectionTrait, EntityTrait, QueryFilter};
use uuid::Uuid;

use crate::model::prelude::SpecValues;
use crate::model::spec_values::{Column, Model};
use crate::store::error::StoreError;

pub async fn find_by_ids<C: ConnectionTrait>(
    db: &C,
    ids: &[Uuid],
) -> Result<Vec<Model>, StoreError> {
    if ids.is_empty() {
        return Ok(Vec::new());
    }
    Ok(SpecValues::find()
        .filter(Column::Id.is_in(ids.iter().copied()))
        .all(db)
        .await?)
}
