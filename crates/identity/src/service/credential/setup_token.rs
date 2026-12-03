use redis::{AsyncCommands, aio::ConnectionManager};
use thiserror::Error;
use uuid::Uuid;

#[derive(Debug, Error)]
pub enum SetupTokenError {
    #[error("[Technical] {0}")]
    ValKey(#[from] redis::RedisError),
}

pub struct SetupTokenStore {
    connection: ConnectionManager,
    ttl_seconds: u64,
}

impl SetupTokenStore {
    pub async fn connect(url: &str, ttl_seconds: u64) -> Result<Self, SetupTokenError> {
        let client = redis::Client::open(url)?;
        let connection = client.get_connection_manager().await?;
        Ok(Self {
            connection,
            ttl_seconds,
        })
    }

    /// 首次发钥匙：`setup:{token}` → `merchant:{id}:{version}`。
    pub async fn issue(&self, token: &str, merchant_id: Uuid) -> Result<(), SetupTokenError> {
        let version = self.version(merchant_id).await?;
        self.save(token, merchant_id, version).await
    }

    /// 重发：版本 +1，所有旧 token 的版本对不上，立即失效。
    pub async fn reissue(&self, token: &str, merchant_id: Uuid) -> Result<(), SetupTokenError> {
        let version = self.bump_version(merchant_id).await?;
        self.save(token, merchant_id, version).await
    }

    async fn save(
        &self,
        token: &str,
        merchant_id: Uuid,
        version: u64,
    ) -> Result<(), SetupTokenError> {
        let mut connection = self.connection.clone();
        let key = format!("setup:{token}");
        let value = format!("merchant:{merchant_id}:{version}");
        let _: () = connection.set_ex(key, value, self.ttl_seconds).await?;
        Ok(())
    }

    /// 取走并作废。GETDEL 是原子的：并发拿同一个 token，只有一个能拿到值。
    pub async fn take(&self, token: &str) -> Result<Option<Uuid>, SetupTokenError> {
        let mut connection = self.connection.clone();
        let key = format!("setup:{token}");
        let value: Option<String> = connection.get_del(key).await?;

        let Some(value) = value else {
            return Ok(None);
        };

        let parts: Vec<&str> = value.split(':').collect();
        if parts.len() != 3 {
            tracing::warn!(
                reason = "malformed_setup_value",
                "设置密码的链接格式不对（setup token 解析失败）"
            );
            return Ok(None);
        }
        if parts[0] != "merchant" {
            tracing::warn!(role = parts[0], "设置密码的链接不属于商户（端类型不对）");
            return Ok(None);
        }

        let Ok(merchant_id) = Uuid::parse_str(parts[1]) else {
            tracing::warn!(
                reason = "bad_merchant_id",
                "设置密码的链接里的商户编号不合法（merchant_id）"
            );
            return Ok(None);
        };
        let Ok(token_version) = parts[2].parse::<u64>() else {
            tracing::warn!(
                reason = "bad_setup_version",
                "设置密码的链接里的版本号不合法"
            );
            return Ok(None);
        };

        // 版本对不上 = 运营重发过邀请，旧链接作废
        let current_version = self.version(merchant_id).await?;
        if token_version != current_version {
            tracing::warn!(
                %merchant_id,
                token_version,
                current_version,
                "设置密码的链接已失效（版本对不上）"
            );
            return Ok(None);
        }

        Ok(Some(merchant_id))
    }

    async fn version(&self, merchant_id: Uuid) -> Result<u64, SetupTokenError> {
        let mut connection = self.connection.clone();
        let key = version_key(merchant_id);

        let value: Option<String> = connection.get(key).await?;
        let Some(value) = value else {
            return Ok(0);
        };

        match value.parse::<u64>() {
            Ok(version) => Ok(version),
            Err(_) => {
                tracing::warn!(
                    reason = "bad_setup_version",
                    "设置密码的版本号不是整数，按 0 处理"
                );
                Ok(0)
            }
        }
    }

    async fn bump_version(&self, merchant_id: Uuid) -> Result<u64, SetupTokenError> {
        let mut connection = self.connection.clone();
        let key = version_key(merchant_id);
        let version: u64 = connection.incr(key, 1).await?;
        Ok(version)
    }
}

fn version_key(merchant_id: Uuid) -> String {
    format!("setup_version:{merchant_id}")
}
