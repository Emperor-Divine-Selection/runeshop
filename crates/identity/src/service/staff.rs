use std::collections::HashMap;

use common::password::hash_password;
use sea_orm::{DatabaseConnection, TransactionTrait};
use serde_json::json;
use uuid::Uuid;

use crate::model::merchants::Model as MerchantModel;
use crate::model::sea_orm_active_enums::{MerchantStatus, PermissionScope};
use crate::service::error::ServiceError;
use crate::service::normalize::{normalize_email, normalize_username};
use crate::service::role::{AuditContext, write_audit};
use crate::service::validate::{validate_email, validate_password, validate_username};
use crate::store::error::StoreError;
use crate::store::merchant::{self, NewMerchant};
use crate::store::merchant_role;

#[derive(Debug)]
pub struct StaffPage {
    pub items: Vec<StaffListItem>,
    pub total: u64,
    pub page: u32,
    pub page_size: u32,
}

#[derive(Debug)]
pub struct StaffListItem {
    pub merchant: MerchantModel,
    pub role_code: String,
    pub role_name: String,
    pub status: String,
}

#[derive(Debug)]
pub struct CreateStaffInput {
    pub username: String,
    pub email: String,
    pub password: String,
    pub role_id: String,
}

pub async fn list(
    db: &DatabaseConnection,
    shop_id: Uuid,
    page: u32,
    page_size: u32,
) -> Result<StaffPage, ServiceError> {
    let page = page.max(1);
    let page_size = page_size.clamp(1, 100);

    let (rows, total) =
        merchant::list_by_shop_page(db, shop_id, page as u64, page_size as u64).await?;

    let role_ids = rows
        .iter()
        .map(|merchant| merchant.role_id)
        .collect::<Vec<_>>();
    let roles = merchant_role::find_by_ids(db, &role_ids).await?;
    let role_map = roles
        .into_iter()
        .map(|role| (role.id, (role.code, role.name)))
        .collect::<HashMap<_, _>>();

    let mut items = Vec::with_capacity(rows.len());
    for merchant in rows {
        let Some((role_code, role_name)) = role_map.get(&merchant.role_id) else {
            return Err(ServiceError::Internal("员工的角色组不存在".to_owned()));
        };

        items.push(StaffListItem {
            status: staff_status(&merchant).to_owned(),
            role_code: role_code.clone(),
            role_name: role_name.clone(),
            merchant,
        });
    }

    Ok(StaffPage {
        items,
        total,
        page,
        page_size,
    })
}

pub async fn create(
    db: &DatabaseConnection,
    shop_id: Uuid,
    input: CreateStaffInput,
    audit_ctx: &AuditContext,
) -> Result<StaffListItem, ServiceError> {
    let username = normalize_username(&input.username);
    let email = normalize_email(&input.email);

    validate_username(&username)?;
    validate_email(&email)?;
    validate_password(&input.password)?;

    let role_id = Uuid::parse_str(&input.role_id)
        .map_err(|_| ServiceError::InvalidParams("角色组编号格式不正确".to_owned()))?;

    let txn = db.begin().await?;

    let role = merchant_role::find_by_id(&txn, role_id)
        .await?
        .ok_or_else(|| ServiceError::InvalidParams("角色组不存在或不可用".to_owned()))?;
    if role.is_protected || role.shop_id != Some(shop_id) {
        return Err(ServiceError::InvalidParams(
            "角色组不存在或不可用".to_owned(),
        ));
    }

    if merchant::find_by_username(&txn, &username).await?.is_some() {
        return Err(ServiceError::Conflict("用户名已被占用".to_owned()));
    }
    if merchant::find_by_email(&txn, &email).await?.is_some() {
        return Err(ServiceError::Conflict("邮箱已被占用".to_owned()));
    }

    let password_hash = hash_password(&input.password)?;
    let merchant = merchant::create(
        &txn,
        NewMerchant {
            id: Uuid::now_v7(),
            shop_id,
            role_id,
            username: username.clone(),
            password_hash: Some(password_hash),
            email: email.clone(),
            must_change_password: true,
        },
    )
    .await
    .map_err(map_staff_unique_error)?;

    write_audit(
        &txn,
        audit_ctx,
        PermissionScope::Merchant,
        Some(shop_id),
        "merchant.staff.created",
        "merchant",
        merchant.id,
        json!({
            "username": username,
            "email": email,
            "role_id": role_id,
            "role_code": role.code,
        }),
    )
    .await?;

    txn.commit().await?;

    Ok(StaffListItem {
        status: staff_status(&merchant).to_owned(),
        role_code: role.code,
        role_name: role.name,
        merchant,
    })
}

fn staff_status(merchant: &MerchantModel) -> &'static str {
    if merchant.password_hash.is_none() {
        "pending"
    } else if merchant.status == MerchantStatus::Frozen {
        "disabled"
    } else {
        "active"
    }
}

fn map_staff_unique_error(err: StoreError) -> ServiceError {
    match &err {
        StoreError::Technical(db_err) if db_err.to_string().contains("duplicate key") => {
            ServiceError::Conflict("用户名或邮箱已被占用".to_owned())
        }
        _ => err.into(),
    }
}
