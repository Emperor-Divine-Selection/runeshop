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

    /// 审批通过时发一把钥匙：`setup:{token}` → `merchant:{id}`，7 天过期。
    pub async fn issue(&self, token: &str, merchant_id: Uuid) -> Result<(), SetupTokenError> {
        let mut connection = self.connection.clone();
        let key = format!("setup:{token}");
        let value = format!("merchant:{merchant_id}");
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

        let Some((role, id)) = value.split_once(':') else {
            tracing::warn!(reason = "malformed_setup_value", "setup token 的值解析失败");
            return Ok(None);
        };
        if role != "merchant" {
            tracing::warn!(role, "setup token 的端类型不对");
            return Ok(None);
        }

        match Uuid::parse_str(id) {
            Ok(merchant_id) => Ok(Some(merchant_id)),
            Err(_) => {
                tracing::warn!(reason = "bad_merchant_id", "setup token 里的 id 不合法");
                Ok(None)
            }
        }
    }
}
