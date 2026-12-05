use sea_orm::{ColumnTrait, ConnectionTrait, EntityTrait, QueryFilter};
use uuid::Uuid;

use crate::model::attribute_definitions::{Column as DefinitionColumn, Model as DefinitionModel};
use crate::model::attribute_options::{Column as OptionColumn, Model as OptionModel};
use crate::model::prelude::{AttributeDefinitions, AttributeOptions};
use crate::store::error::StoreError;

pub async fn find_definitions_by_category<C: ConnectionTrait>(
    db: &C,
    category_id: Uuid,
) -> Result<Vec<DefinitionModel>, StoreError> {
    Ok(AttributeDefinitions::find()
        .filter(DefinitionColumn::CategoryId.eq(category_id))
        .all(db)
        .await?)
}

pub async fn find_options_by_ids<C: ConnectionTrait>(
    db: &C,
    ids: &[Uuid],
) -> Result<Vec<OptionModel>, StoreError> {
    if ids.is_empty() {
        return Ok(Vec::new());
    }
    Ok(AttributeOptions::find()
        .filter(OptionColumn::Id.is_in(ids.iter().copied()))
        .all(db)
        .await?)
}
