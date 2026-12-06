use std::collections::HashMap;

use sea_orm::{DatabaseConnection, TransactionTrait};
use serde_json::{Value, json};
use uuid::Uuid;

use crate::model::merchant_roles::Model as MerchantRoleModel;
use crate::model::sea_orm_active_enums::PermissionScope;
use crate::service::error::ServiceError;
use crate::service::role::{
    AuditContext, map_role_unique_error, normalize_name, parse_uuid, validate_permissions,
    write_audit,
};
use crate::store::merchant;
use crate::store::merchant_role::{self, NewMerchantRole};
use crate::store::merchant_role_permission;

const ACTION_CREATED: &str = "merchant.role.created";
const ACTION_UPDATED: &str = "merchant.role.updated";
const ACTION_DELETED: &str = "merchant.role.deleted";

#[derive(Debug)]
pub struct MerchantRoleDetail {
    pub role: MerchantRoleModel,
    pub permissions: Vec<String>,
}

#[derive(Debug)]
pub struct CreateMerchantRoleInput {
    pub name: String,
    pub permissions: Vec<String>,
}

#[derive(Debug)]
pub struct UpdateMerchantRoleInput {
    pub name: Option<String>,
    /// `None` = 不改权限；`Some([])` = 清空权限
    pub permissions: Option<Vec<String>>,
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

pub async fn create_merchant_role(
    db: &DatabaseConnection,
    shop_id: Uuid,
    input: CreateMerchantRoleInput,
    audit_ctx: &AuditContext,
) -> Result<MerchantRoleDetail, ServiceError> {
    let name = normalize_name(&input.name)?;
    let txn = db.begin().await?;

    ensure_name_available(&txn, shop_id, &name, None).await?;
    let permissions =
        validate_permissions(&txn, PermissionScope::Merchant, &input.permissions).await?;

    let role = merchant_role::create(
        &txn,
        NewMerchantRole {
            id: Uuid::now_v7(),
            shop_id,
            code: Uuid::now_v7().to_string(),
            name: name.clone(),
        },
    )
    .await
    .map_err(map_role_unique_error)?;

    merchant_role_permission::insert_many(&txn, role.id, &permissions).await?;
    write_merchant_audit(
        &txn,
        audit_ctx,
        shop_id,
        ACTION_CREATED,
        role.id,
        json!({ "name": name, "permissions": permissions.clone() }),
    )
    .await?;

    txn.commit().await?;

    Ok(MerchantRoleDetail { role, permissions })
}

pub async fn update_merchant_role(
    db: &DatabaseConnection,
    shop_id: Uuid,
    raw_role_id: &str,
    input: UpdateMerchantRoleInput,
    audit_ctx: &AuditContext,
) -> Result<MerchantRoleDetail, ServiceError> {
    let role_id = parse_uuid(raw_role_id, "角色组编号")?;
    let txn = db.begin().await?;

    let role = find_own_role(&txn, shop_id, role_id).await?;
    if role.is_protected {
        return Err(ServiceError::StateChanged("内置角色不能修改".to_owned()));
    }

    let old_permissions = merchant_role_permission::find_permissions(&txn, role_id).await?;

    let updated_role = match input.name {
        Some(raw) => {
            let name = normalize_name(&raw)?;
            ensure_name_available(&txn, shop_id, &name, Some(role_id)).await?;
            merchant_role::update_name(&txn, role_id, name)
                .await
                .map_err(map_role_unique_error)?
                .ok_or_else(|| ServiceError::StateChanged("角色组不存在".to_owned()))?
        }
        None => role,
    };

    let permissions = match input.permissions {
        Some(raw_permissions) => {
            let validated =
                validate_permissions(&txn, PermissionScope::Merchant, &raw_permissions).await?;
            merchant_role_permission::delete_by_role(&txn, role_id).await?;
            merchant_role_permission::insert_many(&txn, role_id, &validated).await?;
            validated
        }
        None => old_permissions.clone(),
    };

    write_merchant_audit(
        &txn,
        audit_ctx,
        shop_id,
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

    Ok(MerchantRoleDetail {
        role: updated_role,
        permissions,
    })
}

pub async fn delete_merchant_role(
    db: &DatabaseConnection,
    shop_id: Uuid,
    raw_role_id: &str,
    audit_ctx: &AuditContext,
) -> Result<(), ServiceError> {
    let role_id = parse_uuid(raw_role_id, "角色组编号")?;
    let txn = db.begin().await?;

    let role = find_own_role(&txn, shop_id, role_id).await?;
    if role.is_protected {
        return Err(ServiceError::StateChanged("内置角色不能删除".to_owned()));
    }

    if merchant::count_by_role(&txn, role_id).await? > 0 {
        return Err(ServiceError::StateChanged(
            "角色组里还有员工，不能删除".to_owned(),
        ));
    }

    merchant_role::delete(&txn, role_id).await?;
    write_merchant_audit(
        &txn,
        audit_ctx,
        shop_id,
        ACTION_DELETED,
        role_id,
        json!({ "code": role.code, "name": role.name }),
    )
    .await?;

    txn.commit().await?;
    Ok(())
}

async fn find_own_role<C: sea_orm::ConnectionTrait>(
    db: &C,
    shop_id: Uuid,
    role_id: Uuid,
) -> Result<MerchantRoleModel, ServiceError> {
    let role = merchant_role::find_by_id(db, role_id)
        .await?
        .ok_or_else(|| ServiceError::StateChanged("角色组不存在".to_owned()))?;

    if role.shop_id.is_some() && role.shop_id != Some(shop_id) {
        return Err(ServiceError::StateChanged("角色组不存在".to_owned()));
    }

    Ok(role)
}

async fn ensure_name_available<C: sea_orm::ConnectionTrait>(
    db: &C,
    shop_id: Uuid,
    name: &str,
    exclude_role_id: Option<Uuid>,
) -> Result<(), ServiceError> {
    if merchant_role::find_builtin_by_name(db, name)
        .await?
        .is_some()
    {
        return Err(ServiceError::Conflict("内置角色名称不能使用".to_owned()));
    }

    if let Some(existing) = merchant_role::find_by_name_for_shop(db, shop_id, name).await? {
        if Some(existing.id) != exclude_role_id {
            return Err(ServiceError::Conflict("角色组名称已存在".to_owned()));
        }
    }

    Ok(())
}

async fn write_merchant_audit<C: sea_orm::ConnectionTrait>(
    db: &C,
    audit_ctx: &AuditContext,
    shop_id: Uuid,
    action: &str,
    target_id: Uuid,
    detail: Value,
) -> Result<(), ServiceError> {
    write_audit(
        db,
        audit_ctx,
        PermissionScope::Merchant,
        Some(shop_id),
        action,
        "merchant_role",
        target_id,
        detail,
    )
    .await
}
