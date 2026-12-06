use std::collections::HashMap;

use common::password::hash_password;
use sea_orm::{DatabaseConnection, TransactionTrait};
use serde_json::json;
use uuid::Uuid;

use crate::model::operators::Model as OperatorModel;
use crate::model::sea_orm_active_enums::{OperatorStatus, PermissionScope};
use crate::service::error::ServiceError;
use crate::service::normalize::{normalize_email, normalize_username};
use crate::service::role::{AuditContext, parse_uuid, write_audit};
use crate::service::validate::{validate_email, validate_password, validate_username};
use crate::store::error::StoreError;
use crate::store::operator::{self, NewOperator};
use crate::store::operator_role;

#[derive(Debug)]
pub struct OperatorAccountPage {
    pub items: Vec<OperatorAccountItem>,
    pub total: u64,
    pub page: u32,
    pub page_size: u32,
}

#[derive(Debug)]
pub struct OperatorAccountItem {
    pub operator: OperatorModel,
    pub role_code: String,
    pub role_name: String,
    pub status: String,
}

#[derive(Debug)]
pub struct CreateOperatorAccountInput {
    pub username: String,
    pub email: String,
    pub password: String,
    pub role_id: String,
}

pub async fn list(
    db: &DatabaseConnection,
    page: u32,
    page_size: u32,
) -> Result<OperatorAccountPage, ServiceError> {
    let page = page.max(1);
    let page_size = page_size.clamp(1, 100);

    let (rows, total) = operator::list_page(db, page as u64, page_size as u64).await?;
    let role_ids = rows
        .iter()
        .map(|operator| operator.role_id)
        .collect::<Vec<_>>();
    let roles = operator_role::find_by_ids(db, &role_ids).await?;
    let role_map = roles
        .into_iter()
        .map(|role| (role.id, (role.code, role.name)))
        .collect::<HashMap<_, _>>();

    let mut items = Vec::with_capacity(rows.len());
    for operator in rows {
        let Some((role_code, role_name)) = role_map.get(&operator.role_id) else {
            return Err(ServiceError::Internal("运营账号的角色组不存在".to_owned()));
        };

        items.push(OperatorAccountItem {
            status: operator_status(&operator).to_owned(),
            role_code: role_code.clone(),
            role_name: role_name.clone(),
            operator,
        });
    }

    Ok(OperatorAccountPage {
        items,
        total,
        page,
        page_size,
    })
}

pub async fn create(
    db: &DatabaseConnection,
    input: CreateOperatorAccountInput,
    audit_ctx: &AuditContext,
) -> Result<OperatorAccountItem, ServiceError> {
    let username = normalize_username(&input.username);
    let email = normalize_email(&input.email);

    validate_username(&username)?;
    validate_email(&email)?;
    validate_password(&input.password)?;

    let role_id = parse_uuid(&input.role_id, "角色组编号")?;
    let txn = db.begin().await?;

    let role = operator_role::find_by_id(&txn, role_id)
        .await?
        .ok_or_else(|| ServiceError::InvalidParams("角色组不存在或不可用".to_owned()))?;
    if role.is_protected {
        return Err(ServiceError::InvalidParams(
            "角色组不存在或不可用".to_owned(),
        ));
    }

    if operator::find_by_username(&txn, &username).await?.is_some() {
        return Err(ServiceError::Conflict("用户名已被占用".to_owned()));
    }
    if operator::find_by_email(&txn, &email).await?.is_some() {
        return Err(ServiceError::Conflict("邮箱已被占用".to_owned()));
    }

    let password_hash = hash_password(&input.password)?;
    let operator = operator::create(
        &txn,
        NewOperator {
            id: Uuid::now_v7(),
            role_id,
            username: username.clone(),
            password_hash,
            email: email.clone(),
            must_change_password: true,
        },
    )
    .await
    .map_err(map_account_unique_error)?;

    write_audit(
        &txn,
        audit_ctx,
        PermissionScope::Operator,
        None,
        "operator.account.created",
        "operator",
        operator.id,
        json!({
            "username": username,
            "email": email,
            "role_id": role_id,
            "role_code": role.code,
        }),
    )
    .await?;

    txn.commit().await?;

    Ok(OperatorAccountItem {
        status: operator_status(&operator).to_owned(),
        role_code: role.code,
        role_name: role.name,
        operator,
    })
}

fn operator_status(operator: &OperatorModel) -> &'static str {
    if operator.password_hash.is_none() {
        "pending"
    } else if operator.status == OperatorStatus::Disabled {
        "disabled"
    } else {
        "active"
    }
}

fn map_account_unique_error(err: StoreError) -> ServiceError {
    match &err {
        StoreError::Technical(db_err) if db_err.to_string().contains("duplicate key") => {
            ServiceError::Conflict("用户名或邮箱已被占用".to_owned())
        }
        _ => err.into(),
    }
}
