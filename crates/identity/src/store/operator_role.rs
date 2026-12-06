use sea_orm::ActiveValue::Set;
use sea_orm::sea_query::{Expr, ExprTrait, Func};
use sea_orm::{
    ActiveModelTrait, ColumnTrait, ConnectionTrait, EntityTrait, QueryFilter, QueryOrder,
};
use uuid::Uuid;

use crate::model::operator_roles::{ActiveModel, Column, Model};
use crate::model::prelude::OperatorRoles;
use crate::store::error::StoreError;

#[derive(Debug)]
pub struct NewOperatorRole {
    pub id: Uuid,
    pub code: String,
    pub name: String,
}

pub async fn create<C: ConnectionTrait>(
    db: &C,
    data: NewOperatorRole,
) -> Result<Model, StoreError> {
    Ok(ActiveModel {
        id: Set(data.id),
        code: Set(data.code),
        name: Set(data.name),
        ..Default::default()
    }
    .insert(db)
    .await?)
}

pub async fn find_by_id<C: ConnectionTrait>(db: &C, id: Uuid) -> Result<Option<Model>, StoreError> {
    Ok(OperatorRoles::find_by_id(id).one(db).await?)
}

pub async fn find_by_name<C: ConnectionTrait>(
    db: &C,
    name: &str,
) -> Result<Option<Model>, StoreError> {
    Ok(OperatorRoles::find()
        .filter(Func::lower(Expr::col(Column::Name)).eq(name.to_lowercase()))
        .one(db)
        .await?)
}

pub async fn list_all<C: ConnectionTrait>(db: &C) -> Result<Vec<Model>, StoreError> {
    Ok(OperatorRoles::find()
        .order_by_desc(Column::IsProtected)
        .order_by_asc(Column::Name)
        .all(db)
        .await?)
}

pub async fn find_by_ids<C: ConnectionTrait>(
    db: &C,
    ids: &[Uuid],
) -> Result<Vec<Model>, StoreError> {
    if ids.is_empty() {
        return Ok(Vec::new());
    }

    Ok(OperatorRoles::find()
        .filter(Column::Id.is_in(ids.iter().copied()))
        .all(db)
        .await?)
}

pub async fn update_name<C: ConnectionTrait>(
    db: &C,
    id: Uuid,
    name: String,
) -> Result<Option<Model>, StoreError> {
    let rows = OperatorRoles::update_many()
        .col_expr(Column::Name, Expr::value(name))
        .filter(Column::Id.eq(id))
        .exec_with_returning(db)
        .await?;

    Ok(rows.into_iter().next())
}

pub async fn delete<C: ConnectionTrait>(db: &C, id: Uuid) -> Result<bool, StoreError> {
    let result = OperatorRoles::delete_many()
        .filter(Column::Id.eq(id))
        .exec(db)
        .await?;

    Ok(result.rows_affected > 0)
}

pub async fn find_protected_by_code<C: ConnectionTrait>(
    db: &C,
    code: &str,
) -> Result<Option<Model>, StoreError> {
    Ok(OperatorRoles::find()
        .filter(Column::IsProtected.eq(true))
        .filter(Column::Code.eq(code))
        .one(db)
        .await?)
}
