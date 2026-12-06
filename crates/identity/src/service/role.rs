use std::collections::{HashMap, HashSet};
use std::net::IpAddr;

use sea_orm::{DatabaseConnection, TransactionTrait};
use serde_json::{Value, json};
use uuid::Uuid;

use crate::model::merchant_roles::Model as MerchantRoleModel;
use crate::model::operator_roles::Model as RoleModel;
use crate::model::sea_orm_active_enums::PermissionScope;
use crate::service::error::ServiceError;
use crate::store::audit::{self, NewAuditLog};
use crate::store::error::StoreError;
use crate::store::operator_role::{self, NewOperatorRole};
use crate::store::{
    merchant_role, merchant_role_permission, operator, operator_role_permission, permission,
};

const ACTION_CREATED: &str = "operator.role.created";
const ACTION_UPDATED: &str = "operator.role.updated";
const ACTION_DELETED: &str = "operator.role.deleted";

const MAX_NAME_CHARS: usize = 32;

#[derive(Debug)]
pub struct AuditContext {
    pub actor_id: Uuid,
    pub ip: Option<IpAddr>,
    pub user_agent: Option<String>,
}

#[derive(Debug)]
pub struct CreateOperatorRoleInput {
    pub name: String,
    pub permissions: Vec<String>,
}

#[derive(Debug)]
pub struct UpdateOperatorRoleInput {
    pub name: Option<String>,
    /// `None` = 不改权限；`Some([])` = 清空权限
    pub permissions: Option<Vec<String>>,
}

#[derive(Debug)]
pub struct OperatorRoleDetail {
    pub role: RoleModel,
    pub permissions: Vec<String>,
}

#[derive(Debug)]
pub struct MerchantRoleDetail {
    pub role: MerchantRoleModel,
    pub permissions: Vec<String>,
}

pub async fn list_merchant_roles(
    db: &DatabaseConnection,
    shop_id: Uuid,
) -> Result<Vec<MerchantRoleDetail>, ServiceError> {
    let roles = merchant_role::list_for_shop(db, shop_id).await?;
    let role_ids = roles.iter().map(|role| role.id).collect::<Vec<_>>();
    let rows = merchant_role_permission::find_by_role_ids(db, &role_ids).await?;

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

            MerchantRoleDetail { role, permissions }
        })
        .collect())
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

pub async fn create_operator_role(
    db: &DatabaseConnection,
    input: CreateOperatorRoleInput,
    audit_ctx: &AuditContext,
) -> Result<OperatorRoleDetail, ServiceError> {
    let name = normalize_name(&input.name)?;
    let txn = db.begin().await?;

    if operator_role::find_by_name(&txn, &name).await?.is_some() {
        return Err(ServiceError::Conflict("角色组名称已存在".to_owned()));
    }

    let permissions = validate_permissions(&txn, &input.permissions).await?;
    let role = operator_role::create(
        &txn,
        NewOperatorRole {
            id: Uuid::now_v7(),
            code: Uuid::now_v7().to_string(),
            name: name.clone(),
        },
    )
    .await
    .map_err(map_role_unique_error)?;

    operator_role_permission::insert_many(&txn, role.id, &permissions).await?;
    write_audit(
        &txn,
        audit_ctx,
        ACTION_CREATED,
        role.id,
        json!({ "name": name, "permissions": permissions.clone() }),
    )
    .await?;

    txn.commit().await?;

    Ok(OperatorRoleDetail { role, permissions })
}

pub async fn update_operator_role(
    db: &DatabaseConnection,
    raw_role_id: &str,
    input: UpdateOperatorRoleInput,
    audit_ctx: &AuditContext,
) -> Result<OperatorRoleDetail, ServiceError> {
    let role_id = parse_uuid(raw_role_id, "角色组编号")?;
    let txn = db.begin().await?;

    let role = operator_role::find_by_id(&txn, role_id)
        .await?
        .ok_or_else(|| ServiceError::StateChanged("角色组不存在".to_owned()))?;
    if role.is_protected {
        return Err(ServiceError::StateChanged("内置角色不能修改".to_owned()));
    }

    let old_permissions = operator_role_permission::find_permissions(&txn, role_id).await?;

    let updated_role = match input.name {
        Some(raw) => {
            let name = normalize_name(&raw)?;
            if let Some(existing) = operator_role::find_by_name(&txn, &name).await? {
                if existing.id != role_id {
                    return Err(ServiceError::Conflict("角色组名称已存在".to_owned()));
                }
            }

            operator_role::update_name(&txn, role_id, name)
                .await
                .map_err(map_role_unique_error)?
                .ok_or_else(|| ServiceError::StateChanged("角色组不存在".to_owned()))?
        }
        None => role,
    };

    let permissions = match input.permissions {
        Some(raw_permissions) => {
            let validated = validate_permissions(&txn, &raw_permissions).await?;
            operator_role_permission::delete_by_role(&txn, role_id).await?;
            operator_role_permission::insert_many(&txn, role_id, &validated).await?;
            validated
        }
        None => old_permissions.clone(),
    };

    write_audit(
        &txn,
        audit_ctx,
        ACTION_UPDATED,
        role_id,
        json!({
            "name": updated_role.name.clone(),
            "old_permissions": old_permissions,
            "new_permissions": permissions.clone(),
        }),
    )
    .await?;

    txn.commit().await?;

    Ok(OperatorRoleDetail {
        role: updated_role,
        permissions,
    })
}

pub async fn delete_operator_role(
    db: &DatabaseConnection,
    raw_role_id: &str,
    audit_ctx: &AuditContext,
) -> Result<(), ServiceError> {
    let role_id = parse_uuid(raw_role_id, "角色组编号")?;
    let txn = db.begin().await?;

    let role = operator_role::find_by_id(&txn, role_id)
        .await?
        .ok_or_else(|| ServiceError::StateChanged("角色组不存在".to_owned()))?;
    if role.is_protected {
        return Err(ServiceError::StateChanged("内置角色不能删除".to_owned()));
    }

    if operator::count_by_role(&txn, role_id).await? > 0 {
        return Err(ServiceError::StateChanged(
            "角色组里还有账号，不能删除".to_owned(),
        ));
    }

    operator_role::delete(&txn, role_id).await?;
    write_audit(
        &txn,
        audit_ctx,
        ACTION_DELETED,
        role_id,
        json!({ "code": role.code, "name": role.name }),
    )
    .await?;

    txn.commit().await?;
    Ok(())
}

async fn validate_permissions<C: sea_orm::ConnectionTrait>(
    db: &C,
    permissions: &[String],
) -> Result<Vec<String>, ServiceError> {
    let catalog = permission::list_by_scope(db, PermissionScope::Operator).await?;
    let assignable = catalog
        .iter()
        .map(|permission| (permission.code.as_str(), permission.assignable))
        .collect::<HashMap<_, _>>();

    let mut seen = HashSet::new();
    let mut validated = Vec::new();

    for code in permissions {
        let Some(can_assign) = assignable.get(code.as_str()) else {
            return Err(ServiceError::InvalidParams(format!("权限码不存在：{code}")));
        };
        if !can_assign {
            return Err(ServiceError::InvalidParams(format!(
                "这个权限不能分配给自建组：{code}"
            )));
        }
        if seen.insert(code.clone()) {
            validated.push(code.clone());
        }
    }

    Ok(validated)
}

async fn write_audit<C: sea_orm::ConnectionTrait>(
    db: &C,
    audit_ctx: &AuditContext,
    action: &str,
    target_id: Uuid,
    detail: Value,
) -> Result<(), ServiceError> {
    audit::create(
        db,
        NewAuditLog {
            id: Uuid::now_v7(),
            scope: PermissionScope::Operator,
            shop_id: None,
            actor_id: audit_ctx.actor_id,
            action: action.to_owned(),
            target_type: "operator_role".to_owned(),
            target_id: Some(target_id),
            detail,
            ip: audit_ctx.ip.map(|ip| ip.to_string()),
            user_agent: audit_ctx.user_agent.clone(),
        },
    )
    .await?;

    Ok(())
}

fn normalize_name(raw: &str) -> Result<String, ServiceError> {
    let name = raw.trim();
    let length = name.chars().count();

    if !(2..=MAX_NAME_CHARS).contains(&length) {
        return Err(ServiceError::InvalidParams(format!(
            "角色组名称长度必须在 2–{MAX_NAME_CHARS} 个字符之间"
        )));
    }

    Ok(name.to_owned())
}

fn parse_uuid(raw: &str, label: &str) -> Result<Uuid, ServiceError> {
    Uuid::parse_str(raw).map_err(|_| ServiceError::InvalidParams(format!("{label}格式不正确")))
}

fn map_role_unique_error(err: StoreError) -> ServiceError {
    match &err {
        StoreError::Technical(db_err) if db_err.to_string().contains("duplicate key") => {
            ServiceError::Conflict("角色组名称已存在".to_owned())
        }
        _ => err.into(),
    }
}
