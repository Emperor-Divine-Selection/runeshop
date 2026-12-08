use std::net::IpAddr;

use common::role::Role;
use sea_orm::ConnectionTrait;
use uuid::Uuid;

use crate::store::login_audit;

pub const PASSWORD_TOO_LONG: &str = "password_too_long";
pub const UNKNOWN_USER: &str = "unknown_user";
pub const UNACTIVATED: &str = "unactivated";
pub const WRONG_PASSWORD: &str = "wrong_password";
pub const ACCOUNT_FROZEN: &str = "account_frozen";
pub const ACCOUNT_DISABLED: &str = "account_disabled";
pub const SHOP_FROZEN: &str = "shop_frozen";

/// 登录失败审计：写失败只记日志，不影响登录响应。
pub async fn failure<C: ConnectionTrait>(
    db: &C,
    role: Role,
    user_id: Option<Uuid>,
    username: &str,
    reason: &str,
    client_ip: Option<IpAddr>,
    user_agent: Option<&str>,
) {
    if let Err(err) =
        login_audit::record_failure(db, role, user_id, username, reason, client_ip, user_agent)
            .await
    {
        tracing::error!(
            error = %err,
            role = role.as_str(),
            username,
            reason,
            "记录登录失败审计失败（login_audits）"
        );
    }
}
