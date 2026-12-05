use sea_orm::ActiveValue::Set;
use sea_orm::sea_query::{Expr, ExprTrait, Func};
use sea_orm::{
    ActiveEnum, ActiveModelTrait, ColumnTrait, ConnectionTrait, EntityTrait, FromQueryResult,
    PaginatorTrait, QueryFilter, QueryOrder, QuerySelect,
};
use uuid::Uuid;

use crate::model::categories::{ActiveModel, Column, Model};
use crate::model::prelude::{Categories, Products};
use crate::model::products::Column as ProductColumn;
use crate::model::sea_orm_active_enums::CategoryStatus;
use crate::store::error::StoreError;

#[derive(Debug)]
pub struct NewCategory {
    pub id: Uuid,
    pub parent_id: Option<Uuid>,
    pub name: String,
    pub sort_order: i32,
}

pub async fn find_by_id<C: ConnectionTrait>(db: &C, id: Uuid) -> Result<Option<Model>, StoreError> {
    Ok(Categories::find_by_id(id).one(db).await?)
}

pub async fn find_all<C: ConnectionTrait>(db: &C) -> Result<Vec<Model>, StoreError> {
    Ok(Categories::find()
        .order_by_asc(Column::SortOrder)
        .all(db)
        .await?)
}

pub async fn find_by_parent_and_name<C: ConnectionTrait>(
    db: &C,
    parent_id: Option<Uuid>,
    name: &str,
) -> Result<Option<Model>, StoreError> {
    let mut query =
        Categories::find().filter(Func::lower(Expr::col(Column::Name)).eq(name.to_lowercase()));

    query = match parent_id {
        Some(parent_id) => query.filter(Column::ParentId.eq(parent_id)),
        None => query.filter(Column::ParentId.is_null()),
    };

    Ok(query.one(db).await?)
}

pub async fn create<C: ConnectionTrait>(db: &C, data: NewCategory) -> Result<Model, StoreError> {
    Ok(ActiveModel {
        id: Set(data.id),
        parent_id: Set(data.parent_id),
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
    let rows = Categories::update_many()
        .col_expr(Column::Name, Expr::value(name.to_owned()))
        .col_expr(Column::SortOrder, Expr::value(sort_order))
        .filter(Column::Id.eq(id))
        .exec_with_returning(db)
        .await?;

    Ok(rows.into_iter().next())
}

pub async fn move_to<C: ConnectionTrait>(
    db: &C,
    id: Uuid,
    parent_id: Option<Uuid>,
) -> Result<Option<Model>, StoreError> {
    let rows = Categories::update_many()
        .col_expr(Column::ParentId, Expr::value(parent_id))
        .filter(Column::Id.eq(id))
        .exec_with_returning(db)
        .await?;

    Ok(rows.into_iter().next())
}

pub async fn set_status<C: ConnectionTrait>(
    db: &C,
    id: Uuid,
    status: CategoryStatus,
) -> Result<Option<Model>, StoreError> {
    let rows = Categories::update_many()
        .col_expr(Column::Status, Expr::value(status.to_value()))
        .filter(Column::Id.eq(id))
        .exec_with_returning(db)
        .await?;

    Ok(rows.into_iter().next())
}

pub async fn delete<C: ConnectionTrait>(db: &C, id: Uuid) -> Result<bool, StoreError> {
    let result = Categories::delete_many()
        .filter(Column::Id.eq(id))
        .exec(db)
        .await?;

    Ok(result.rows_affected > 0)
}

pub async fn count_children<C: ConnectionTrait>(db: &C, id: Uuid) -> Result<u64, StoreError> {
    Ok(Categories::find()
        .filter(Column::ParentId.eq(id))
        .count(db)
        .await?)
}

pub async fn has_children<C: ConnectionTrait>(db: &C, id: Uuid) -> Result<bool, StoreError> {
    Ok(count_children(db, id).await? > 0)
}

pub async fn count_products_for_category<C: ConnectionTrait>(
    db: &C,
    id: Uuid,
) -> Result<u64, StoreError> {
    Ok(Products::find()
        .filter(ProductColumn::CategoryId.eq(id))
        .count(db)
        .await?)
}

#[derive(Debug, FromQueryResult)]
pub struct CategoryProductCount {
    pub category_id: Uuid,
    pub product_count: i64,
}

pub async fn count_products_by_category_ids<C: ConnectionTrait>(
    db: &C,
    ids: &[Uuid],
) -> Result<Vec<CategoryProductCount>, StoreError> {
    if ids.is_empty() {
        return Ok(Vec::new());
    }

    Ok(Products::find()
        .select_only()
        .column(ProductColumn::CategoryId)
        .column_as(ProductColumn::Id.count(), "product_count")
        .filter(ProductColumn::CategoryId.is_in(ids.iter().copied()))
        .group_by(ProductColumn::CategoryId)
        .into_model::<CategoryProductCount>()
        .all(db)
        .await?)
}
