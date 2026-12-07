use std::net::IpAddr;

use common::password::{hash_password, verify_password};
use common::role::Role;
use sea_orm::ConnectionTrait;
use uuid::Uuid;

use crate::model::sea_orm_active_enums::{MerchantStatus, ShopStatus};
use crate::service::credential::{login_attempt::LoginAttemptStore, session::SessionStore};
use crate::service::error::ServiceError;
use crate::service::validate::{password_too_long, validate_nickname, validate_password};
use crate::store::merchant::{
    find_by_id, update_nickname as update_merchant_nickname,
    update_password_hash_if_matches as update_merchant_password_hash,
};
use crate::store::{merchant_role, merchant_role_permission, shop};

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
