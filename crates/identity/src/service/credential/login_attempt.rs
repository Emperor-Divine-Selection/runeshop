use std::net::IpAddr;

use common::role::Role;
use redis::{AsyncCommands, Script, aio::ConnectionManager};
use thiserror::Error;

use crate::service::error::ServiceError;

/// 连续失败多少次后锁定。
pub const MAX_LOGIN_FAILURES: u64 = 5;

/// 同一个 IP 在窗口内失败过的不同账号数上限（撞库防线）。
pub const MAX_ACCOUNTS_PER_IP: u64 = 20;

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

    /// 锁定检查：账号失败次数、或这个 IP 失败过的不同账号数，达到阈值就返回 1007。
    ///
    /// 放在 `normalize_username` 之后、查库之前 —— 锁定状态下不查库、不跑 Argon2。
    /// 读计数失败时 fail-open：计数器是防滥用，不是授权；Valkey 抖动不该让全站登录变 500。
    pub async fn ensure_allowed(
        &self,
        role: Role,
        username: &str,
        client_ip: Option<IpAddr>,
    ) -> Result<(), ServiceError> {
        if let Some(ip) = client_ip {
            self.ensure_ip_allowed(ip).await?;
        }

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

    /// 同一个 IP 在窗口内失败过的不同账号数超限 → 1007。
    ///
    /// 数「不同账号」而不是「失败次数」，是为了不误伤 NAT 后面各自登录的用户：
    /// 他们在同一个 IP 上失败，但用的是自己的账号。
    async fn ensure_ip_allowed(&self, ip: IpAddr) -> Result<(), ServiceError> {
        let mut connection = self.connection.clone();
        let key = ip_key(ip);

        let result: Result<u64, redis::RedisError> = connection.scard(key).await;
        let count = match result {
            Ok(count) => count,
            Err(err) => {
                tracing::error!(error = %err, "读取这个 IP 上失败过的账号数失败");
                return Ok(());
            }
        };

        if count >= MAX_ACCOUNTS_PER_IP {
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
    ///
    /// **不清 IP 集合**：否则攻击者只要有一个正常账号，登录一次就能把 IP 计数洗掉。
    pub async fn clear(&self, role: Role, username: &str) {
        let mut connection = self.connection.clone();
        let key = failure_key(role, username);

        let result: Result<usize, redis::RedisError> = connection.del(key).await;
        if let Err(err) = result {
            tracing::error!(error = %err, "清空登录失败计数失败");
        }
    }

    /// 记一次失败：账号计数 +1，IP 的「失败账号集合」加入这个账号。
    ///
    /// 写失败只记日志（fail-open），不影响登录响应。
    pub async fn record_failure(&self, role: Role, username: &str, client_ip: Option<IpAddr>) {
        if let Err(err) = self.increment(role, username).await {
            tracing::error!(error = %err, "记录登录失败次数失败");
        }

        if let Some(ip) = client_ip {
            if let Err(err) = self.increment_ip(ip, role, username).await {
                tracing::error!(error = %err, "记录这个 IP 上失败过的账号数失败");
            }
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

    /// 把账号加入这个 IP 的「失败账号集合」，返回集合大小。
    async fn increment_ip(
        &self,
        ip: IpAddr,
        role: Role,
        username: &str,
    ) -> Result<u64, LoginAttemptError> {
        let mut connection = self.connection.clone();
        let key = ip_key(ip);
        let member = format!("{}:{username}", role.as_str());

        let count: u64 = Script::new(IP_INCREMENT_SCRIPT)
            .key(key)
            .arg(member)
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

/// 同一个 IP 的失败账号集合：SADD 成员；只有 key 还没有 TTL 时才设置（固定窗口），
/// 返回集合大小。
const IP_INCREMENT_SCRIPT: &str = r#"
redis.call('SADD', KEYS[1], ARGV[1])
if redis.call('TTL', KEYS[1]) == -1 then
    redis.call('EXPIRE', KEYS[1], ARGV[2])
end
return redis.call('SCARD', KEYS[1])
"#;

fn failure_key(role: Role, username: &str) -> String {
    format!("login:fail:{}:{username}", role.as_str())
}

fn ip_key(ip: IpAddr) -> String {
    format!("login:seen:ip:{ip}")
}
