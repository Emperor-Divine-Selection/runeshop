use sea_orm::{ColumnTrait, ConnectionTrait, EntityTrait, QueryFilter, QueryOrder};

use crate::model::permissions::{Column, Model};
use crate::model::prelude::Permissions;
use crate::model::sea_orm_active_enums::PermissionScope;
use crate::store::error::StoreError;

/// 按端列出权限目录；角色组界面按这份清单勾选。
pub async fn list_by_scope<C: ConnectionTrait>(
    db: &C,
    scope: PermissionScope,
) -> Result<Vec<Model>, StoreError> {
    Ok(Permissions::find()
        .filter(Column::Scope.eq(scope))
        .order_by_asc(Column::SortOrder)
        .order_by_asc(Column::Code)
        .all(db)
        .await?)
}
