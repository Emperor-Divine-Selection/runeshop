use sea_orm::{ColumnTrait, ConnectionTrait, EntityTrait, PaginatorTrait, QueryFilter, QueryOrder};
use uuid::Uuid;

use crate::model::categories::{Column, Model};
use crate::model::prelude::Categories;
use crate::store::error::StoreError;

pub async fn find_by_id<C: ConnectionTrait>(db: &C, id: Uuid) -> Result<Option<Model>, StoreError> {
    Ok(Categories::find_by_id(id).one(db).await?)
}

pub async fn find_all<C: ConnectionTrait>(db: &C) -> Result<Vec<Model>, StoreError> {
    Ok(Categories::find()
        .order_by_asc(Column::SortOrder)
        .all(db)
        .await?)
}

pub async fn has_children<C: ConnectionTrait>(db: &C, id: Uuid) -> Result<bool, StoreError> {
    let count = Categories::find()
        .filter(Column::ParentId.eq(id))
        .count(db)
        .await?;
    Ok(count > 0)
}
