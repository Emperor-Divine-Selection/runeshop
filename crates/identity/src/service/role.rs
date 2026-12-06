use std::collections::HashMap;

use sea_orm::DatabaseConnection;
use uuid::Uuid;

use crate::model::operator_roles::Model as RoleModel;
use crate::service::error::ServiceError;
use crate::store::{operator_role, operator_role_permission};

#[derive(Debug)]
pub struct OperatorRoleDetail {
    pub role: RoleModel,
    pub permissions: Vec<String>,
}

pub async fn list_operator_roles(
    db: &DatabaseConnection,
) -> Result<Vec<OperatorRoleDetail>, ServiceError> {
    let roles = operator_role::list_all(db).await?;
    let role_ids = roles.iter().map(|role| role.id).collect::<Vec<_>>();
    let rows = operator_role_permission::find_by_role_ids(db, &role_ids).await?;

    let mut permissions_by_role: HashMap<Uuid, Vec<String>> = HashMap::new();
    for row in rows {
        permissions_by_role
            .entry(row.role_id)
            .or_default()
            .push(row.permission);
    }

    Ok(roles
        .into_iter()
        .map(|role| {
            let permissions = if role.is_protected {
                vec!["*".to_owned()]
            } else {
                permissions_by_role.remove(&role.id).unwrap_or_default()
            };

            OperatorRoleDetail { role, permissions }
        })
        .collect())
}
