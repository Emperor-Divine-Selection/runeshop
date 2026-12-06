use sea_orm::{ColumnTrait, ConnectionTrait, EntityTrait, QueryFilter, QueryOrder};
use uuid::Uuid;

use crate::model::operator_roles::{Column, Model};
use crate::model::prelude::OperatorRoles;
use crate::store::error::StoreError;

pub async fn find_by_id<C: ConnectionTrait>(db: &C, id: Uuid) -> Result<Option<Model>, StoreError> {
    Ok(OperatorRoles::find_by_id(id).one(db).await?)
}

pub async fn list_all<C: ConnectionTrait>(db: &C) -> Result<Vec<Model>, StoreError> {
    Ok(OperatorRoles::find()
        .order_by_desc(Column::IsProtected)
        .order_by_asc(Column::Name)
        .all(db)
        .await?)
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
