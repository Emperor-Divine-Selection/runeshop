use std::collections::HashMap;

use common::role::Role;
use sea_orm::{ConnectionTrait, DatabaseConnection, TransactionTrait};
use uuid::Uuid;

use crate::model::merchant_roles::Model as MerchantRoleModel;
use crate::model::merchants::Model as MerchantModel;
use crate::model::sea_orm_active_enums::{MerchantStatus, PermissionScope};
use crate::model::shops::Model as ShopModel;
use crate::service::credential::session::SessionStore;
use crate::service::error::ServiceError;
use crate::service::normalize::normalize_keyword;
use crate::service::role::{AuditContext, write_audit};
use crate::store::merchant::{find_by_id, list_page, update_status as update_merchant_status};
use crate::store::{merchant_role, shop};

pub struct MerchantListItem {
    pub merchant: MerchantModel,
    pub shop_name: String,
    pub role: String,
}

pub struct MerchantPage {
    pub items: Vec<MerchantListItem>,
    pub total: u64,
    pub page: u32,
    pub page_size: u32,
}

#[derive(Debug)]
pub struct OperatorMerchantDetail {
    pub merchant: MerchantModel,
    pub shop: ShopModel,
    pub role: MerchantRoleModel,
}

pub async fn get_operator_merchant<C: ConnectionTrait>(
    db: &C,
    merchant_id: Uuid,
) -> Result<OperatorMerchantDetail, ServiceError> {
    let merchant = find_by_id(db, merchant_id)
        .await?
        .ok_or_else(|| ServiceError::StateChanged("商户不存在".to_owned()))?;

    let shop = shop::find_by_id(db, merchant.shop_id)
        .await?
        .ok_or_else(|| ServiceError::Internal("商户的店铺不存在".to_owned()))?;

    let role = merchant_role::find_by_id(db, merchant.role_id)
        .await?
        .ok_or_else(|| ServiceError::Internal("商户的角色组不存在".to_owned()))?;

    Ok(OperatorMerchantDetail {
        merchant,
        shop,
        role,
    })
}

pub fn merchant_status_label(status: &MerchantStatus) -> &'static str {
    match status {
        MerchantStatus::Active => "active",
        MerchantStatus::Frozen => "frozen",
    }
}

pub async fn set_operator_merchant_status(
    db: &DatabaseConnection,
    sessions: &SessionStore,
    merchant_id: Uuid,
    status: MerchantStatus,
    audit_ctx: &AuditContext,
) -> Result<MerchantModel, ServiceError> {
    let txn = db.begin().await?;

    let current = find_by_id(&txn, merchant_id)
        .await?
        .ok_or_else(|| ServiceError::StateChanged("商户不存在".to_owned()))?;

    if current.status == status {
        txn.commit().await?;
        return Ok(current);
    }

    let updated = update_merchant_status(&txn, merchant_id, status.clone())
        .await?
        .ok_or_else(|| ServiceError::StateChanged("商户不存在".to_owned()))?;

    if status == MerchantStatus::Frozen {
        sessions.bump_version(Role::Merchant, &merchant_id).await?;
    }

    let (action, status_label) = if status == MerchantStatus::Frozen {
        ("operator.merchant.frozen", "frozen")
    } else {
        ("operator.merchant.unfrozen", "active")
    };

    write_audit(
        &txn,
        audit_ctx,
        PermissionScope::Operator,
        Some(current.shop_id),
        action,
        "merchant",
        merchant_id,
        serde_json::json!({
            "username": current.username,
            "status": status_label,
        }),
    )
    .await?;

    txn.commit().await?;
    Ok(updated)
}

/// 运营看全部商户；`status = None` 表示全部。
pub async fn list_all<C: ConnectionTrait>(
    db: &C,
    status: Option<MerchantStatus>,
    keyword: Option<String>,
    role: Option<String>,
    page: u32,
    page_size: u32,
) -> Result<MerchantPage, ServiceError> {
    let page = page.max(1);
    let page_size = page_size.clamp(1, 100);
    let keyword = normalize_keyword(keyword);

    let role_filter = match normalize_keyword(role).as_deref() {
        None => None,
        Some("owner") => Some(true),
        Some("staff") => Some(false),
        Some(_) => {
            return Err(ServiceError::InvalidParams(
                "角色筛选值不正确，只能是 owner 或 staff".to_owned(),
            ));
        }
    };
    let owner_role_id = if role_filter.is_some() {
        merchant_role::find_builtin_by_code(db, "owner")
            .await?
            .map(|role| role.id)
    } else {
        None
    };
    let (role_id, exclude_role_id) = match (role_filter, owner_role_id) {
        (Some(true), Some(owner_role_id)) => (Some(owner_role_id), None),
        (Some(false), Some(owner_role_id)) => (None, Some(owner_role_id)),
        (Some(_), None) => return Err(ServiceError::Internal("缺少 owner 角色".to_owned())),
        (None, _) => (None, None),
    };

    let (rows, total) = list_page(
        db,
        status,
        keyword,
        role_id,
        exclude_role_id,
        page as u64,
        page_size as u64,
    )
    .await?;

    let role_ids: Vec<Uuid> = rows.iter().map(|(merchant, _)| merchant.role_id).collect();
    let roles = merchant_role::find_by_ids(db, &role_ids).await?;
    let role_names: HashMap<Uuid, String> =
        roles.into_iter().map(|role| (role.id, role.code)).collect();

    let items = rows
        .into_iter()
        .map(|(merchant, shop)| MerchantListItem {
            shop_name: shop.map(|shop| shop.name).unwrap_or_default(),
            role: role_names
                .get(&merchant.role_id)
                .cloned()
                .unwrap_or_default(),
            merchant,
        })
        .collect();

    Ok(MerchantPage {
        items,
        total,
        page,
        page_size,
    })
}
