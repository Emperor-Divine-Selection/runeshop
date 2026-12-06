use sea_orm::ActiveValue::Set;
use sea_orm::sea_query::{Expr, ExprTrait, Func};
use sea_orm::{
    ActiveModelTrait, ColumnTrait, ConnectionTrait, EntityTrait, QueryFilter, QueryOrder,
};
use uuid::Uuid;

use crate::model::prelude::SpecGroups;
use crate::model::spec_groups::{ActiveModel, Column, Model};
use crate::store::error::StoreError;

#[derive(Debug)]
pub struct NewSpecGroup {
    pub id: Uuid,
    pub name: String,
    pub sort_order: i32,
}

pub async fn find_by_ids<C: ConnectionTrait>(
    db: &C,
    ids: &[Uuid],
) -> Result<Vec<Model>, StoreError> {
    if ids.is_empty() {
        return Ok(Vec::new());
    }
    Ok(SpecGroups::find()
        .filter(Column::Id.is_in(ids.iter().copied()))
        .all(db)
        .await?)
}

pub async fn find_all<C: ConnectionTrait>(db: &C) -> Result<Vec<Model>, StoreError> {
    Ok(SpecGroups::find()
        .order_by_asc(Column::SortOrder)
        .order_by_asc(Column::Name)
        .all(db)
        .await?)
}

pub async fn find_by_id<C: ConnectionTrait>(db: &C, id: Uuid) -> Result<Option<Model>, StoreError> {
    Ok(SpecGroups::find_by_id(id).one(db).await?)
}

pub async fn find_by_name<C: ConnectionTrait>(
    db: &C,
    name: &str,
) -> Result<Option<Model>, StoreError> {
    Ok(SpecGroups::find()
        .filter(Func::lower(Expr::col(Column::Name)).eq(name.to_lowercase()))
        .one(db)
        .await?)
}

pub async fn create<C: ConnectionTrait>(db: &C, data: NewSpecGroup) -> Result<Model, StoreError> {
    Ok(ActiveModel {
        id: Set(data.id),
        name: Set(data.name),
        sort_order: Set(data.sort_order),
        ..Default::default()
    }
    .insert(db)
    .await?)
}

pub async fn update_fields<C: ConnectionTrait>(
    db: &C,
    id: Uuid,
    name: &str,
    sort_order: i32,
) -> Result<Option<Model>, StoreError> {
    let rows = SpecGroups::update_many()
        .col_expr(Column::Name, Expr::value(name.to_owned()))
        .col_expr(Column::SortOrder, Expr::value(sort_order))
        .filter(Column::Id.eq(id))
        .exec_with_returning(db)
        .await?;

    Ok(rows.into_iter().next())
}

pub async fn delete<C: ConnectionTrait>(db: &C, id: Uuid) -> Result<bool, StoreError> {
    let result = SpecGroups::delete_many()
        .filter(Column::Id.eq(id))
        .exec(db)
        .await?;

    Ok(result.rows_affected > 0)
}
