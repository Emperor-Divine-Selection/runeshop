use std::net::IpAddr;

use common::password::{hash_password, verify_dummy_password, verify_password};
use common::role::Role;
use sea_orm::ConnectionTrait;
use uuid::Uuid;

use crate::model::customers::Model;
use crate::service::LoginInput;
use crate::service::credential::{
    login_attempt::LoginAttemptStore, session::SessionStore, token::generate_token,
};
use crate::service::error::ServiceError;
use crate::service::login_audit as login_audit_event;
use crate::service::normalize::{normalize_email, normalize_username};
use crate::service::validate::{
    password_too_long, validate_email, validate_nickname, validate_password, validate_username,
};
use crate::store::customer::{
    NewCustomer, create, find_by_email, find_by_id, find_by_username,
    update_nickname as update_customer_nickname,
    update_password_hash_if_matches as update_customer_password_hash,
};
use crate::store::login_audit;

#[derive(Debug)]
pub struct RegisterInput {
    pub username: String,
    pub email: String,
    pub password: String,
}

/// 注册。**不自动登录** —— 不建 session，调用方拿到的只有新行（§7）。
pub async fn register<C: ConnectionTrait>(
    db: &C,
    input: RegisterInput,
) -> Result<Model, ServiceError> {
    // 1. 先归一化：后面的校验和查重都必须基于归一化后的值
    let username = normalize_username(&input.username);
    let email = normalize_email(&input.email);

    // 2. 再校验：参数不合法就不该产生数据库往返
    validate_username(&username)?;
    validate_email(&email)?;
    validate_password(&input.password)?;

    // 3. 查重（便宜）。用归一化后的值查，否则 "ALICE" 查不到库里的 "alice"
    if find_by_username(db, &username).await?.is_some() {
        return Err(ServiceError::Conflict("用户名已被占用".to_owned()));
    }

    if find_by_email(db, &email).await?.is_some() {
        return Err(ServiceError::Conflict("邮箱已被注册".to_owned()));
    }

    // 4. 最后才哈希（贵，一次约 50ms）。放前面等于让人用重复请求白嫖 CPU
    let password_hash = hash_password(&input.password)?;

    // 5. 建号。id 由应用生成（UUID v7），数据库没有默认值
    let new_customer = NewCustomer {
        id: Uuid::now_v7(),
        username,
        email,
        password_hash,
    };

    Ok(create(db, new_customer).await?)
}

/// 登录。成功返回 `(token, 那一行)`。
///
/// **不返回 DTO** —— proto 的 `LoginResponse` 是步 5 的事，service 只产数据。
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
            Role::Customer,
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
        .ensure_allowed(Role::Customer, &username, client_ip)
        .await?;

    // 用户名不存在与密码错必须返回【同一条】错误（踩坑 51），
    // 否则等于送攻击者一个「这个用户名存在吗」的查询接口。
    let Some(customer) = find_by_username(db, &username).await? else {
        verify_dummy_password(&input.password)?;
        attempts
            .record_failure(Role::Customer, &username, client_ip)
            .await;
        login_audit_event::failure(
            db,
            Role::Customer,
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

    if !verify_password(&customer.password_hash, &input.password)? {
        attempts
            .record_failure(Role::Customer, &username, client_ip)
            .await;
        login_audit_event::failure(
            db,
            Role::Customer,
            Some(customer.id),
            &customer.username,
            login_audit_event::WRONG_PASSWORD,
            client_ip,
            user_agent,
        )
        .await;
        return Err(ServiceError::InvalidCredentials(
            "用户名或密码错误".to_owned(),
        ));
    }

    attempts.clear(Role::Customer, &username).await;

    // 顺序纪律（踩坑 78）：先算 token、判完所有条件，**最后**才写外部系统。
    // 反过来写就是「登录失败但 Valkey 里留了一个 24h 的孤儿 token」。
    let token = generate_token()?;
    session.save(&token, Role::Customer, &customer.id).await?;

    if let Err(err) = login_audit::record(
        db,
        Role::Customer,
        customer.id,
        &customer.username,
        client_ip,
        user_agent,
    )
    .await
    {
        tracing::error!(error = %err, user_id = %customer.id, "记录登录日志失败（login_audits）");
    }

    Ok(token)
}

/// 按 id 取顾客。给 `GetCustomer` RPC 和 `me` 共用。
/// 取当前用户资料。§7 的 `GET /auth/me` 走的就是它 —— gateway 已经用
/// `ValidateSession` 拿到 user_id 了，所以这里只认 id，不再解析 token。
pub async fn me<C: ConnectionTrait>(db: &C, user_id: Uuid) -> Result<Model, ServiceError> {
    find_by_id(db, user_id).await?.ok_or_else(|| {
        tracing::warn!(reason = "customer_missing", "账号不存在");
        ServiceError::Unauthorized("账号不存在".to_owned())
    })
}

pub async fn logout(session: &SessionStore, token: &str) -> Result<(), ServiceError> {
    session.delete(token).await?;
    Ok(())
}

/// 更新昵称：空串 = 清空。返回写入后的值。
pub async fn update_nickname<C: ConnectionTrait>(
    db: &C,
    user_id: Uuid,
    nickname: &str,
) -> Result<Option<String>, ServiceError> {
    let nickname = validate_nickname(nickname)?;

    let updated = update_customer_nickname(db, user_id, nickname.clone()).await?;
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
    user_id: Uuid,
    client_ip: Option<IpAddr>,
    old_password: &str,
    new_password: &str,
) -> Result<(), ServiceError> {
    let Some(customer) = find_by_id(db, user_id).await? else {
        return Err(ServiceError::Unauthorized("账号不存在".to_owned()));
    };

    attempts
        .ensure_allowed(Role::Customer, &customer.username, client_ip)
        .await?;

    if password_too_long(old_password) {
        attempts
            .record_failure(Role::Customer, &customer.username, client_ip)
            .await;
        return Err(ServiceError::InvalidCredentials("旧密码不正确".to_owned()));
    }

    let old_password_hash = customer.password_hash.clone();

    if !verify_password(&old_password_hash, old_password)? {
        attempts
            .record_failure(Role::Customer, &customer.username, client_ip)
            .await;
        return Err(ServiceError::InvalidCredentials("旧密码不正确".to_owned()));
    }

    validate_password(new_password)?;
    if new_password == old_password {
        return Err(ServiceError::InvalidParams(
            "新密码不能与旧密码相同".to_owned(),
        ));
    }

    let password_hash = hash_password(new_password)?;

    // 先踢人：改库失败时密码没变，用户还能用旧密码重新登录
    sessions.bump_version(Role::Customer, &user_id).await?;

    let updated =
        update_customer_password_hash(db, user_id, old_password_hash, password_hash).await?;
    if !updated {
        return Err(ServiceError::StateChanged(
            "密码已被修改，请重新登录".to_owned(),
        ));
    }

    attempts.clear(Role::Customer, &customer.username).await;

    Ok(())
}
