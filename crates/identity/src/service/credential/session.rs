use common::role::Role;
use redis::{AsyncCommands, aio::ConnectionManager};
use sea_orm::sqlx::types::Uuid;
use thiserror::Error;

use crate::service::error::ServiceError;

#[derive(Debug, Error)]
pub enum SessionError {
    #[error("[Technical] {0}")]
    ValKey(#[from] redis::RedisError),
}

pub struct SessionStore {
    connection: ConnectionManager,
    ttl_seconds: u64,
}

pub struct SessionIdentity {
    pub role: Role,
    pub user_id: Uuid,
}

impl SessionStore {
    pub async fn connect(url: &str, ttl_seconds: u64) -> Result<Self, SessionError> {
        let client = redis::Client::open(url)?;
        let connection = client.get_connection_manager().await?;
        Ok(Self {
            connection,
            ttl_seconds,
        })
    }

    pub async fn save(&self, token: &str, role: Role, user_id: &Uuid) -> Result<(), SessionError> {
        // 把「当前版本」写进 token；改密码时版本 +1，旧 token 全部失效
        let version = self.version(role, user_id).await?;

        let mut connection = self.connection.clone();
        let key = format!("session:{token}");
        let value = format!("{}:{user_id}:{version}", role.as_str());
        let _: () = connection.set_ex(key, value, self.ttl_seconds).await?;
        Ok(())
    }

    pub async fn load(&self, token: &str) -> Result<Option<SessionIdentity>, SessionError> {
        let mut connection = self.connection.clone();
        let key = format!("session:{token}");
        let value: Option<String> = connection.get(key).await?;
        let Some(value) = value else {
            return Ok(None);
        };

        // 格式：{role}:{user_id}:{version}
        let parts: Vec<&str> = value.split(':').collect();
        if parts.len() != 3 {
            tracing::warn!(
                reason = "malformed_session_value",
                "登录凭证格式不对（session value 解析失败）"
            );
            return Ok(None);
        }

        let Some(role) = Role::parse(parts[0]) else {
            tracing::warn!(reason = "unknown_role", "登录凭证里的角色不认识（role）");
            return Ok(None);
        };
        let Ok(user_id) = Uuid::parse_str(parts[1]) else {
            tracing::warn!(
                reason = "bad_user_id",
                "登录凭证里的用户编号不合法（user_id）"
            );
            return Ok(None);
        };
        let Ok(token_version) = parts[2].parse::<u64>() else {
            tracing::warn!(reason = "bad_session_version", "登录凭证里的版本号不合法");
            return Ok(None);
        };

        // 版本对不上 = 改过密码 / 被踢下线
        let current_version = self.version(role, &user_id).await?;
        if token_version != current_version {
            tracing::warn!(
                role = role.as_str(),
                %user_id,
                token_version,
                current_version,
                "登录凭证已失效（版本对不上）"
            );
            return Ok(None);
        }

        Ok(Some(SessionIdentity { role, user_id }))
    }

    /// 账号的当前 session 版本；没有记录 = 0。
    async fn version(&self, role: Role, user_id: &Uuid) -> Result<u64, SessionError> {
        let mut connection = self.connection.clone();
        let key = version_key(role, user_id);

        let value: Option<String> = connection.get(key).await?;
        let Some(value) = value else {
            return Ok(0);
        };

        match value.parse::<u64>() {
            Ok(version) => Ok(version),
            Err(_) => {
                tracing::warn!(
                    reason = "bad_session_version",
                    "登录凭证版本不是整数，按 0 处理"
                );
                Ok(0)
            }
        }
    }

    /// 版本 +1：这个账号所有旧 session 立即失效。
    pub async fn bump_version(&self, role: Role, user_id: &Uuid) -> Result<u64, SessionError> {
        let mut connection = self.connection.clone();
        let key = version_key(role, user_id);
        let version: u64 = connection.incr(key, 1).await?;
        Ok(version)
    }

    pub async fn delete(&self, token: &str) -> Result<(), SessionError> {
        let mut connection = self.connection.clone();
        let key = format!("session:{token}");
        let _: i64 = connection.del(key).await?;
        Ok(())
    }
}

fn version_key(role: Role, user_id: &Uuid) -> String {
    format!("session_version:{}:{user_id}", role.as_str())
}

/// 验证 token，返回它代表的身份。
///
/// 三张账号表（customers / merchants / operators）都在 identity 这一个进程里，
/// 所以三端共用这一份实现 —— 但它属于 credential，不属于 common：
/// 放 common 会让 gateway / catalog / order 都被迫依赖 redis 客户端。
///
/// 这里不查库：session 是凭证缓存，资料查询是 customer::me 的事（§4.4）。
pub async fn validate_session(
    sessions: &SessionStore,
    token: &str,
) -> Result<Option<SessionIdentity>, ServiceError> {
    if token.is_empty() {
        return Ok(None);
    }

    // SessionError 已经 #[from] 进 ServiceError::Cache，所以 ? 直接用
    Ok(sessions.load(token).await?)
}
