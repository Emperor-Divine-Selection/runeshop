use sea_orm::ActiveValue::Set;
use sea_orm::sea_query::{Expr, ExprTrait, Func};
use sea_orm::{
    ActiveModelTrait, ColumnTrait, ConnectionTrait, EntityTrait, PaginatorTrait, QueryFilter,
    QueryOrder,
};
use uuid::Uuid;

use crate::model::prelude::{SkuSpecValues, SpecValues};
use crate::model::sku_spec_values::Column as SkuSpecValueColumn;
use crate::model::spec_values::{ActiveModel, Column, Model};
use crate::store::error::StoreError;

#[derive(Debug)]
pub struct NewSpecValue {
    pub id: Uuid,
    pub spec_group_id: Uuid,
    pub value: String,
    pub sort_order: i32,
}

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

pub async fn find_all<C: ConnectionTrait>(db: &C) -> Result<Vec<Model>, StoreError> {
    Ok(SpecValues::find()
        .order_by_asc(Column::SpecGroupId)
        .order_by_asc(Column::SortOrder)
        .order_by_asc(Column::Value)
        .all(db)
        .await?)
}

pub async fn find_by_group<C: ConnectionTrait>(
    db: &C,
    spec_group_id: Uuid,
) -> Result<Vec<Model>, StoreError> {
    Ok(SpecValues::find()
        .filter(Column::SpecGroupId.eq(spec_group_id))
        .order_by_asc(Column::SortOrder)
        .order_by_asc(Column::Value)
        .all(db)
        .await?)
}

pub async fn find_by_id<C: ConnectionTrait>(db: &C, id: Uuid) -> Result<Option<Model>, StoreError> {
    Ok(SpecValues::find_by_id(id).one(db).await?)
}

pub async fn find_by_group_and_value<C: ConnectionTrait>(
    db: &C,
    spec_group_id: Uuid,
    value: &str,
) -> Result<Option<Model>, StoreError> {
    Ok(SpecValues::find()
        .filter(Column::SpecGroupId.eq(spec_group_id))
        .filter(Func::lower(Expr::col(Column::Value)).eq(value.to_lowercase()))
        .one(db)
        .await?)
}

pub async fn create<C: ConnectionTrait>(db: &C, data: NewSpecValue) -> Result<Model, StoreError> {
    Ok(ActiveModel {
        id: Set(data.id),
        spec_group_id: Set(data.spec_group_id),
        value: Set(data.value),
        sort_order: Set(data.sort_order),
        ..Default::default()
    }
    .insert(db)
    .await?)
}

pub async fn update_fields<C: ConnectionTrait>(
    db: &C,
    id: Uuid,
    value: &str,
    sort_order: i32,
) -> Result<Option<Model>, StoreError> {
    let rows = SpecValues::update_many()
        .col_expr(Column::Value, Expr::value(value.to_owned()))
        .col_expr(Column::SortOrder, Expr::value(sort_order))
        .filter(Column::Id.eq(id))
        .exec_with_returning(db)
        .await?;

    Ok(rows.into_iter().next())
}

pub async fn delete<C: ConnectionTrait>(db: &C, id: Uuid) -> Result<bool, StoreError> {
    let result = SpecValues::delete_many()
        .filter(Column::Id.eq(id))
        .exec(db)
        .await?;

    Ok(result.rows_affected > 0)
}

pub async fn count_usage<C: ConnectionTrait>(db: &C, id: Uuid) -> Result<u64, StoreError> {
    Ok(SkuSpecValues::find()
        .filter(SkuSpecValueColumn::SpecValueId.eq(id))
        .count(db)
        .await?)
}

pub async fn count_usage_by_value_ids<C: ConnectionTrait>(
    db: &C,
    ids: &[Uuid],
) -> Result<u64, StoreError> {
    if ids.is_empty() {
        return Ok(0);
    }
    Ok(SkuSpecValues::find()
        .filter(SkuSpecValueColumn::SpecValueId.is_in(ids.iter().copied()))
        .count(db)
        .await?)
}
