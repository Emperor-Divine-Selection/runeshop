use common::role::Role;
use redis::{AsyncCommands, Script, aio::ConnectionManager};
use thiserror::Error;

use crate::service::error::ServiceError;

/// 连续失败多少次后锁定。
pub const MAX_LOGIN_FAILURES: u64 = 5;

/// 失败计数的固定窗口，也是锁定时长（秒）。
pub const LOGIN_FAILURE_WINDOW_SECONDS: u64 = 15 * 60;

#[derive(Debug, Error)]
pub enum LoginAttemptError {
    #[error("[Technical] {0}")]
    ValKey(#[from] redis::RedisError),
}

pub struct LoginAttemptStore {
    connection: ConnectionManager,
    ttl_seconds: u64,
}

impl LoginAttemptStore {
    pub async fn connect(url: &str, ttl_seconds: u64) -> Result<Self, LoginAttemptError> {
        let client = redis::Client::open(url)?;
        let connection = client.get_connection_manager().await?;
        Ok(Self {
            connection,
            ttl_seconds,
        })
    }

    /// 锁定检查：窗口内失败次数达到阈值就返回 1007。
    ///
    /// 放在 `normalize_username` 之后、查库之前 —— 锁定状态下不查库、不跑 Argon2。
    /// 读计数失败时 fail-open：计数器是防滥用，不是授权；Valkey 抖动不该让全站登录变 500。
    pub async fn ensure_allowed(&self, role: Role, username: &str) -> Result<(), ServiceError> {
        let mut connection = self.connection.clone();
        let key = failure_key(role, username);

        let result: Result<Option<u64>, redis::RedisError> = connection.get(key).await;
        let count = match result {
            Ok(count) => count.unwrap_or(0),
            Err(err) => {
                tracing::error!(error = %err, "读取登录失败计数失败");
                return Ok(());
            }
        };

        if count >= MAX_LOGIN_FAILURES {
            return Err(ServiceError::TooManyAttempts(format!(
                "尝试次数过多，请 {} 分钟后再试",
                LOGIN_FAILURE_WINDOW_SECONDS / 60
            )));
        }

        Ok(())
    }

    /// 登录成功：清空这个端 + 账号的失败计数。
    ///
    /// 不返回 `Result`：删除失败只记日志，不能把已经成功的登录变成 500；
    /// 退一步说，key 也会在窗口到期后自己消失。
    pub async fn clear(&self, role: Role, username: &str) {
        let mut connection = self.connection.clone();
        let key = failure_key(role, username);

        let result: Result<usize, redis::RedisError> = connection.del(key).await;
        if let Err(err) = result {
            tracing::error!(error = %err, "清空登录失败计数失败");
        }
    }

    /// 记一次失败。写失败只记日志（fail-open），不影响登录响应。
    pub async fn record_failure(&self, role: Role, username: &str) {
        if let Err(err) = self.increment(role, username).await {
            tracing::error!(error = %err, "记录登录失败次数失败");
        }
    }

    /// INCR 和 EXPIRE 必须原子：分开写时如果 EXPIRE 失败，
    /// key 就永不过期，账号会被永久锁死。Lua 整段在 Valkey 里执行。
    async fn increment(&self, role: Role, username: &str) -> Result<u64, LoginAttemptError> {
        let mut connection = self.connection.clone();
        let key = failure_key(role, username);

        let count: u64 = Script::new(INCREMENT_SCRIPT)
            .key(key)
            .arg(self.ttl_seconds)
            .invoke_async(&mut connection)
            .await?;

        Ok(count)
    }
}

/// 固定窗口：只有第一次失败时设置 TTL，后续失败不续期。
const INCREMENT_SCRIPT: &str = r#"
local count = redis.call('INCR', KEYS[1])
if count == 1 then
    redis.call('EXPIRE', KEYS[1], ARGV[1])
end
return count
"#;

fn failure_key(role: Role, username: &str) -> String {
    format!("login:fail:{}:{username}", role.as_str())
}
