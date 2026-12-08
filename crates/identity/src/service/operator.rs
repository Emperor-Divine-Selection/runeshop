use std::net::IpAddr;

use std::env;

use common::password::{hash_password, verify_dummy_password, verify_password};
use common::role::Role;
use sea_orm::ConnectionTrait;
use uuid::Uuid;

use crate::model::sea_orm_active_enums::OperatorStatus;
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
use crate::store::login_audit;
use crate::store::operator::{
    NewOperator, create, find_any, find_by_id, find_by_username,
    update_nickname as update_operator_nickname,
    update_password_hash_if_matches as update_operator_password_hash,
};
use crate::store::{operator_role, operator_role_permission};

const BOOTSTRAP_USERNAME: &str = "BOOTSTRAP_ADMIN_USERNAME";
const BOOTSTRAP_EMAIL: &str = "BOOTSTRAP_ADMIN_EMAIL";
const BOOTSTRAP_PASSWORD: &str = "BOOTSTRAP_ADMIN_PASSWORD";

/// 运营登录。和商户登录同构：查表 → 验密 → 查状态 → 写 session。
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
            Role::Operator,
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
        .ensure_allowed(Role::Operator, &username, client_ip)
        .await?;

    let Some(operator) = find_by_username(db, &username).await? else {
        verify_dummy_password(&input.password)?;
        attempts
            .record_failure(Role::Operator, &username, client_ip)
            .await;
        login_audit_event::failure(
            db,
            Role::Operator,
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

    // 未激活（还没设密码）与密码错返回同一条错误，防账号枚举
    let Some(password_hash) = operator.password_hash.as_deref() else {
        verify_dummy_password(&input.password)?;
        attempts
            .record_failure(Role::Operator, &username, client_ip)
            .await;
        login_audit_event::failure(
            db,
            Role::Operator,
            Some(operator.id),
            &operator.username,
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
            .record_failure(Role::Operator, &username, client_ip)
            .await;
        login_audit_event::failure(
            db,
            Role::Operator,
            Some(operator.id),
            &operator.username,
            login_audit_event::WRONG_PASSWORD,
            client_ip,
            user_agent,
        )
        .await;
        return Err(ServiceError::InvalidCredentials(
            "用户名或密码错误".to_owned(),
        ));
    }

    // 密码验证通过后才检查状态
    if operator.status != OperatorStatus::Active {
        login_audit_event::failure(
            db,
            Role::Operator,
            Some(operator.id),
            &operator.username,
            login_audit_event::ACCOUNT_DISABLED,
            client_ip,
            user_agent,
        )
        .await;
        return Err(ServiceError::Unauthorized("账号已被停用".to_owned()));
    }

    // 成功才清零：失败分支一个都不能清
    attempts.clear(Role::Operator, &username).await;

    let token = generate_token()?;
    session.save(&token, Role::Operator, &operator.id).await?;

    if let Err(err) = login_audit::record(
        db,
        Role::Operator,
        operator.id,
        &operator.username,
        client_ip,
        user_agent,
    )
    .await
    {
        tracing::error!(error = %err, user_id = %operator.id, "记录登录日志失败（login_audits）");
    }

    Ok(token)
}

/// 运营资料：账号 + 权限（`/operator/me` 用这个）。
#[derive(Debug)]
pub struct OperatorProfile {
    pub id: Uuid,
    pub username: String,
    pub email: String,
    pub nickname: Option<String>,
    pub avatar_key: Option<String>,
    pub permissions: Vec<String>,
    pub must_change_password: bool,
}

pub async fn me_operator<C: ConnectionTrait>(
    db: &C,
    operator_id: Uuid,
) -> Result<OperatorProfile, ServiceError> {
    let Some(operator) = find_by_id(db, operator_id).await? else {
        return Err(ServiceError::Unauthorized("账号不存在".to_owned()));
    };

    if operator.status != OperatorStatus::Active {
        return Err(ServiceError::Unauthorized("账号已被停用".to_owned()));
    }

    let Some(role) = operator_role::find_by_id(db, operator.role_id).await? else {
        tracing::error!(
            operator_id = %operator_id,
            role_id = %operator.role_id,
            "运营的角色不存在"
        );
        return Err(ServiceError::Internal("运营数据不完整".to_owned()));
    };

    // super_admin 返回 "*"（全部权限）
    let permissions = if role.code == "super_admin" {
        vec!["*".to_owned()]
    } else {
        operator_role_permission::find_permissions(db, operator.role_id).await?
    };

    Ok(OperatorProfile {
        id: operator.id,
        username: operator.username,
        email: operator.email,
        nickname: operator.nickname,
        avatar_key: operator.avatar_key,
        permissions,
        must_change_password: operator.must_change_password,
    })
}

/// 启动时建第一个超管（幂等）。
///
/// - `operators` 非空 → 跳过
/// - 没配 `BOOTSTRAP_ADMIN_*` → 记一条 warn 后跳过（不阻断启动）
pub async fn bootstrap_super_admin<C: ConnectionTrait>(db: &C) -> Result<(), ServiceError> {
    if find_any(db).await?.is_some() {
        tracing::info!("运营账号表里已有数据，跳过创建初始管理员（operators）");
        return Ok(());
    }

    let (Ok(username), Ok(email), Ok(password)) = (
        env::var(BOOTSTRAP_USERNAME),
        env::var(BOOTSTRAP_EMAIL),
        env::var(BOOTSTRAP_PASSWORD),
    ) else {
        tracing::warn!("没有配置初始管理员（BOOTSTRAP_ADMIN_*），跳过创建");
        return Ok(());
    };

    let username = normalize_username(&username);
    let email = normalize_email(&email);

    validate_username(&username)?;
    validate_email(&email)?;
    validate_password(&password)?;

    let Some(role) = operator_role::find_protected_by_code(db, "super_admin").await? else {
        tracing::error!("运营角色表里找不到超级管理员角色（operator_roles / super_admin）");
        return Err(ServiceError::Internal("缺少 super_admin 角色".to_owned()));
    };

    let password_hash = hash_password(&password)?;

    let operator = create(
        db,
        NewOperator {
            id: Uuid::now_v7(),
            role_id: role.id,
            username,
            password_hash,
            email,
            must_change_password: false,
        },
    )
    .await?;

    tracing::info!(
        operator_id = %operator.id,
        username = %operator.username,
        "已创建初始超级管理员"
    );

    Ok(())
}

/// 更新昵称：空串 = 清空。停用账号不能改。
pub async fn update_nickname<C: ConnectionTrait>(
    db: &C,
    operator_id: Uuid,
    nickname: &str,
) -> Result<Option<String>, ServiceError> {
    let nickname = validate_nickname(nickname)?;

    let Some(operator) = find_by_id(db, operator_id).await? else {
        return Err(ServiceError::Unauthorized("账号不存在".to_owned()));
    };
    if operator.status != OperatorStatus::Active {
        return Err(ServiceError::Unauthorized("账号已被停用".to_owned()));
    }

    let updated = update_operator_nickname(db, operator_id, nickname.clone()).await?;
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
    operator_id: Uuid,
    client_ip: Option<IpAddr>,
    old_password: &str,
    new_password: &str,
) -> Result<(), ServiceError> {
    let Some(operator) = find_by_id(db, operator_id).await? else {
        return Err(ServiceError::Unauthorized("账号不存在".to_owned()));
    };

    attempts
        .ensure_allowed(Role::Operator, &operator.username, client_ip)
        .await?;

    if operator.status != OperatorStatus::Active {
        return Err(ServiceError::Unauthorized("账号已被停用".to_owned()));
    }

    let Some(old_password_hash) = operator.password_hash.clone() else {
        return Err(ServiceError::Unauthorized(
            "账号还没有设置登录密码，请联系管理员完成激活".to_owned(),
        ));
    };
    if password_too_long(old_password) {
        attempts
            .record_failure(Role::Operator, &operator.username, client_ip)
            .await;
        return Err(ServiceError::InvalidCredentials("旧密码不正确".to_owned()));
    }

    if !verify_password(&old_password_hash, old_password)? {
        attempts
            .record_failure(Role::Operator, &operator.username, client_ip)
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

    sessions.bump_version(Role::Operator, &operator_id).await?;

    let updated =
        update_operator_password_hash(db, operator_id, old_password_hash, new_password_hash)
            .await?;
    if !updated {
        return Err(ServiceError::StateChanged(
            "密码已被修改，请重新登录".to_owned(),
        ));
    }

    attempts.clear(Role::Operator, &operator.username).await;

    Ok(())
}
