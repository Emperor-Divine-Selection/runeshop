use std::collections::HashMap;
use std::net::IpAddr;

use common::password::{hash_password, verify_password};
use common::role::Role;
use sea_orm::{ConnectionTrait, DatabaseConnection, TransactionTrait};
use uuid::Uuid;

use crate::model::merchant_roles::Model as MerchantRoleModel;
use crate::model::merchants::Model as MerchantModel;
use crate::model::sea_orm_active_enums::{MerchantStatus, PermissionScope, ShopStatus};
use crate::model::shops::Model as ShopModel;
use crate::service::LoginInput;
use crate::service::credential::{
    login_attempt::LoginAttemptStore, session::SessionStore, setup_token::SetupTokenStore,
    token::generate_token,
};
use crate::service::error::ServiceError;
use crate::service::normalize::{normalize_keyword, normalize_username};
use crate::service::role::{AuditContext, write_audit};
use crate::service::validate::{password_too_long, validate_nickname, validate_password};
use crate::store::login_audit;
use crate::store::merchant::{
    find_by_id, find_by_username, list_page, set_password_hash_if_null,
    update_nickname as update_merchant_nickname,
    update_password_hash_if_matches as update_merchant_password_hash,
    update_status as update_merchant_status,
};
use crate::store::{merchant_role, merchant_role_permission, shop};

/// 商户登录。
///
/// 顺序纪律（踩坑 78）：所有判定走完、token 算好，**最后**才写 Valkey。
pub async fn login<C: ConnectionTrait>(
    db: &C,
    session: &SessionStore,
    attempts: &LoginAttemptStore,
    client_ip: Option<IpAddr>,
    user_agent: Option<&str>,
    input: LoginInput,
) -> Result<String, ServiceError> {
    let username = normalize_username(&input.username);

    // 超长密码直接拒绝，不跑 Argon2
    if password_too_long(&input.password) {
        return Err(ServiceError::InvalidCredentials(
            "用户名或密码错误".to_owned(),
        ));
    }

    // 锁定检查放在最前：锁定状态下不查库、不跑 Argon2
    attempts
        .ensure_allowed(Role::Merchant, &username, client_ip)
        .await?;

    // 用户名不存在与密码错必须返回【同一条】错误（踩坑 51）
    let Some(merchant) = find_by_username(db, &username).await? else {
        attempts
            .record_failure(Role::Merchant, &username, client_ip)
            .await;
        return Err(ServiceError::InvalidCredentials(
            "用户名或密码错误".to_owned(),
        ));
    };

    // 未激活（还没通过邀请链接设密码）：同样返回「用户名或密码错误」，
    // 否则等于告诉攻击者「这个账号存在，只是没激活」
    let Some(password_hash) = merchant.password_hash.as_deref() else {
        attempts
            .record_failure(Role::Merchant, &username, client_ip)
            .await;
        return Err(ServiceError::InvalidCredentials(
            "用户名或密码错误".to_owned(),
        ));
    };

    if !verify_password(password_hash, &input.password)? {
        attempts
            .record_failure(Role::Merchant, &username, client_ip)
            .await;
        return Err(ServiceError::InvalidCredentials(
            "用户名或密码错误".to_owned(),
        ));
    }

    // 密码验证通过之后才检查状态 —— 否则会泄露「账号存在但被冻结」
    if merchant.status != MerchantStatus::Active {
        return Err(ServiceError::Unauthorized("账号已被冻结".to_owned()));
    }

    ensure_shop_active(db, merchant.shop_id).await?;

    // 成功才清零：失败分支一个都不能清
    attempts.clear(Role::Merchant, &username).await;

    let token = generate_token()?;
    session.save(&token, Role::Merchant, &merchant.id).await?;

    if let Err(err) = login_audit::record(
        db,
        Role::Merchant,
        merchant.id,
        &merchant.username,
        client_ip,
        user_agent,
    )
    .await
    {
        tracing::error!(error = %err, user_id = %merchant.id, "记录登录日志失败（login_audits）");
    }

    Ok(token)
}

/// 用邀请 token 设置密码（激活账号）。
///
/// 顺序是刻意的：
/// 1. **先校验密码** —— 纯计算、无副作用；密码不合格时 token 还没被消费
/// 2. `take` 原子地取走 token —— 并发请求只有一个能拿到
/// 3. 查账号、判状态
/// 4. 写库用 `WHERE password_hash IS NULL` 兜底 —— 第二次激活必然失败
pub async fn set_password<C: ConnectionTrait>(
    db: &C,
    setup_tokens: &SetupTokenStore,
    token: &str,
    password: &str,
) -> Result<(), ServiceError> {
    validate_password(password)?;

    let Some(merchant_id) = setup_tokens.take(token).await? else {
        return Err(ServiceError::StateChanged(
            "邀请链接已失效或已被使用，请联系运营重发".to_owned(),
        ));
    };

    let Some(merchant) = find_by_id(db, merchant_id).await? else {
        tracing::warn!(%merchant_id, "设置密码的链接指向的商户不存在");
        return Err(ServiceError::StateChanged(
            "邀请链接已失效，请联系运营重发".to_owned(),
        ));
    };

    if merchant.password_hash.is_some() {
        return Err(ServiceError::StateChanged(
            "账号已激活，请直接登录".to_owned(),
        ));
    }

    let password_hash = hash_password(password)?;
    let updated = set_password_hash_if_null(db, merchant_id, password_hash).await?;
    if !updated {
        return Err(ServiceError::StateChanged(
            "账号已激活，请直接登录".to_owned(),
        ));
    }

    Ok(())
}

/// 店铺冻结 = 整店停业；商户登录 / 取资料 / 权限接口都走这里。
async fn ensure_shop_active<C: ConnectionTrait>(db: &C, shop_id: Uuid) -> Result<(), ServiceError> {
    let Some(shop) = shop::find_by_id(db, shop_id).await? else {
        return Err(ServiceError::Internal("商户的店铺不存在".to_owned()));
    };

    if shop.status != ShopStatus::Active {
        return Err(ServiceError::Unauthorized("店铺已被冻结".to_owned()));
    }

    Ok(())
}

/// 商户资料：账号 + 店铺 + 权限（`/merchant/me` 用这个）。
#[derive(Debug)]
pub struct MerchantProfile {
    pub id: Uuid,
    pub username: String,
    pub email: String,
    pub nickname: Option<String>,
    pub avatar_key: Option<String>,
    pub shop_id: Uuid,
    pub shop_name: String,
    pub permissions: Vec<String>,
    pub must_change_password: bool,
}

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

pub async fn me_merchant<C: ConnectionTrait>(
    db: &C,
    merchant_id: Uuid,
) -> Result<MerchantProfile, ServiceError> {
    let Some(merchant) = find_by_id(db, merchant_id).await? else {
        return Err(ServiceError::Unauthorized("账号不存在".to_owned()));
    };

    // 冻结的账号即使还有效的 session，也不该继续拿资料
    if merchant.status != MerchantStatus::Active {
        return Err(ServiceError::Unauthorized("账号已被冻结".to_owned()));
    }

    let Some(shop) = shop::find_by_id(db, merchant.shop_id).await? else {
        tracing::error!(
            merchant_id = %merchant_id,
            shop_id = %merchant.shop_id,
            "商户的店铺不存在"
        );
        return Err(ServiceError::Internal("商户数据不完整".to_owned()));
    };

    if shop.status != ShopStatus::Active {
        return Err(ServiceError::Unauthorized("店铺已被冻结".to_owned()));
    }

    let Some(role) = merchant_role::find_by_id(db, merchant.role_id).await? else {
        tracing::error!(
            merchant_id = %merchant_id,
            role_id = %merchant.role_id,
            "商户的角色不存在"
        );
        return Err(ServiceError::Internal("商户数据不完整".to_owned()));
    };

    // owner 返回 "*"（全部权限），和 §11.5 的特判保持一致
    let permissions = if role.code == "owner" {
        vec!["*".to_owned()]
    } else {
        merchant_role_permission::find_permissions(db, merchant.role_id).await?
    };

    Ok(MerchantProfile {
        id: merchant.id,
        username: merchant.username,
        email: merchant.email,
        nickname: merchant.nickname,
        avatar_key: merchant.avatar_key,
        shop_id: shop.id,
        shop_name: shop.name,
        permissions,
        must_change_password: merchant.must_change_password,
    })
}

/// 更新昵称：空串 = 清空。冻结账号不能改。
pub async fn update_nickname<C: ConnectionTrait>(
    db: &C,
    merchant_id: Uuid,
    nickname: &str,
) -> Result<Option<String>, ServiceError> {
    let nickname = validate_nickname(nickname)?;

    let Some(merchant) = find_by_id(db, merchant_id).await? else {
        return Err(ServiceError::Unauthorized("账号不存在".to_owned()));
    };
    if merchant.status != MerchantStatus::Active {
        return Err(ServiceError::Unauthorized("账号已被冻结".to_owned()));
    }

    let updated = update_merchant_nickname(db, merchant_id, nickname.clone()).await?;
    if !updated {
        return Err(ServiceError::Unauthorized("账号不存在".to_owned()));
    }

    Ok(nickname)
}

/// 改密码：校验旧密码，更新 hash，并把该账号所有 session 踢下线。
pub async fn change_password<C: ConnectionTrait>(
    db: &C,
    sessions: &SessionStore,
    attempts: &LoginAttemptStore,
    merchant_id: Uuid,
    client_ip: Option<IpAddr>,
    old_password: &str,
    new_password: &str,
) -> Result<(), ServiceError> {
    let Some(merchant) = find_by_id(db, merchant_id).await? else {
        return Err(ServiceError::Unauthorized("账号不存在".to_owned()));
    };

    attempts
        .ensure_allowed(Role::Merchant, &merchant.username, client_ip)
        .await?;

    if merchant.status != MerchantStatus::Active {
        return Err(ServiceError::Unauthorized("账号已被冻结".to_owned()));
    }

    let Some(old_password_hash) = merchant.password_hash.clone() else {
        return Err(ServiceError::Unauthorized(
            "账号还没有设置登录密码，请先通过邀请邮件完成激活".to_owned(),
        ));
    };
    if password_too_long(old_password) {
        attempts
            .record_failure(Role::Merchant, &merchant.username, client_ip)
            .await;
        return Err(ServiceError::InvalidCredentials("旧密码不正确".to_owned()));
    }

    if !verify_password(&old_password_hash, old_password)? {
        attempts
            .record_failure(Role::Merchant, &merchant.username, client_ip)
            .await;
        return Err(ServiceError::InvalidCredentials("旧密码不正确".to_owned()));
    }

    validate_password(new_password)?;
    if new_password == old_password {
        return Err(ServiceError::InvalidParams(
            "新密码不能与旧密码相同".to_owned(),
        ));
    }

    let new_password_hash = hash_password(new_password)?;

    sessions.bump_version(Role::Merchant, &merchant_id).await?;

    let updated =
        update_merchant_password_hash(db, merchant_id, old_password_hash, new_password_hash)
            .await?;
    if !updated {
        return Err(ServiceError::StateChanged(
            "密码已被修改，请重新登录".to_owned(),
        ));
    }

    attempts.clear(Role::Merchant, &merchant.username).await;

    Ok(())
}
