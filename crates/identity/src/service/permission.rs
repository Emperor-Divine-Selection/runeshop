use sea_orm::DatabaseConnection;

use crate::model::permissions::Model as PermissionModel;
use crate::model::sea_orm_active_enums::PermissionScope;
use crate::service::error::ServiceError;
use crate::store::permission;

pub async fn list(
    db: &DatabaseConnection,
    scope: PermissionScope,
) -> Result<Vec<PermissionModel>, ServiceError> {
    Ok(permission::list_by_scope(db, scope).await?)
}
