use std::net::IpAddr;

use common::password::{hash_password, verify_dummy_password, verify_password};
use common::role::Role;
use sea_orm::ConnectionTrait;

use crate::model::sea_orm_active_enums::MerchantStatus;
use crate::service::LoginInput;
use crate::service::credential::{
    login_attempt::LoginAttemptStore, session::SessionStore, setup_token::SetupTokenStore,
    token::generate_token,
};
use crate::service::error::ServiceError;
use crate::service::login_audit as login_audit_event;
use crate::service::normalize::normalize_username;
use crate::service::validate::{password_too_long, validate_password};
use crate::store::login_audit;
use crate::store::merchant::{find_by_id, find_by_username, set_password_hash_if_null};

use super::support::ensure_shop_active;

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
        login_audit_event::failure(
            db,
            Role::Merchant,
            None,
            &username,
            login_audit_event::PASSWORD_TOO_LONG,
            client_ip,
            user_agent,
        )
        .await;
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
        verify_dummy_password(&input.password)?;
        attempts
            .record_failure(Role::Merchant, &username, client_ip)
            .await;
        login_audit_event::failure(
            db,
            Role::Merchant,
            None,
            &username,
            login_audit_event::UNKNOWN_USER,
            client_ip,
            user_agent,
        )
        .await;
        return Err(ServiceError::InvalidCredentials(
            "用户名或密码错误".to_owned(),
        ));
    };

    // 未激活（还没通过邀请链接设密码）：同样返回「用户名或密码错误」，
    // 否则等于告诉攻击者「这个账号存在，只是没激活」
    let Some(password_hash) = merchant.password_hash.as_deref() else {
        verify_dummy_password(&input.password)?;
        attempts
            .record_failure(Role::Merchant, &username, client_ip)
            .await;
        login_audit_event::failure(
            db,
            Role::Merchant,
            Some(merchant.id),
            &merchant.username,
            login_audit_event::UNACTIVATED,
            client_ip,
            user_agent,
        )
        .await;
        return Err(ServiceError::InvalidCredentials(
            "用户名或密码错误".to_owned(),
        ));
    };

    if !verify_password(password_hash, &input.password)? {
        attempts
            .record_failure(Role::Merchant, &username, client_ip)
            .await;
        login_audit_event::failure(
            db,
            Role::Merchant,
            Some(merchant.id),
            &merchant.username,
            login_audit_event::WRONG_PASSWORD,
            client_ip,
            user_agent,
        )
        .await;
        return Err(ServiceError::InvalidCredentials(
            "用户名或密码错误".to_owned(),
        ));
    }

    // 密码验证通过之后才检查状态 —— 否则会泄露「账号存在但被冻结」
    if merchant.status != MerchantStatus::Active {
        login_audit_event::failure(
            db,
            Role::Merchant,
            Some(merchant.id),
            &merchant.username,
            login_audit_event::ACCOUNT_FROZEN,
            client_ip,
            user_agent,
        )
        .await;
        return Err(ServiceError::Unauthorized("账号已被冻结".to_owned()));
    }

    if let Err(err) = ensure_shop_active(db, merchant.shop_id).await {
        login_audit_event::failure(
            db,
            Role::Merchant,
            Some(merchant.id),
            &merchant.username,
            login_audit_event::SHOP_FROZEN,
            client_ip,
            user_agent,
        )
        .await;
        return Err(err);
    }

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
