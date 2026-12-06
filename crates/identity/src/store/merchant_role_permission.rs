use sea_orm::{ColumnTrait, ConnectionTrait, EntityTrait, QueryFilter};
use uuid::Uuid;

use crate::model::merchant_role_permissions::Column;
use crate::model::prelude::MerchantRolePermissions;
use crate::store::error::StoreError;

/// 某个角色被授予的所有权限码。
pub async fn find_permissions<C: ConnectionTrait>(
    db: &C,
    role_id: Uuid,
) -> Result<Vec<String>, StoreError> {
    let rows = MerchantRolePermissions::find()
        .filter(Column::RoleId.eq(role_id))
        .all(db)
        .await?;

    Ok(rows.into_iter().map(|row| row.permission).collect())
}

/// 角色列表一次查出所有权限，避免 N+1。
pub async fn find_by_role_ids<C: ConnectionTrait>(
    db: &C,
    role_ids: &[Uuid],
) -> Result<Vec<crate::model::merchant_role_permissions::Model>, StoreError> {
    if role_ids.is_empty() {
        return Ok(Vec::new());
    }

    Ok(MerchantRolePermissions::find()
        .filter(Column::RoleId.is_in(role_ids.iter().copied()))
        .all(db)
        .await?)
}
