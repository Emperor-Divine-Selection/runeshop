use std::collections::HashMap;
use std::time::{Duration, Instant};

use redis::AsyncCommands;
use redis::aio::ConnectionManager;
use redis::streams::{
    StreamClaimReply, StreamId, StreamPendingCountReply, StreamReadOptions, StreamReadReply,
};
use sea_orm::DatabaseConnection;
use thiserror::Error;
use uuid::Uuid;

use crate::store::error::StoreError;
use crate::store::shop_visibility;

const STREAM_NAME: &str = "shop.events";
const DEAD_STREAM_NAME: &str = "shop.events.dead";
const GROUP_NAME: &str = "catalog-shop";
const CONSUMER_NAME: &str = "catalog-1";
const BATCH_SIZE: usize = 10;
const CLAIM_BATCH: usize = 10;
const POLL_INTERVAL: Duration = Duration::from_millis(500);
const RECOVERY_INTERVAL: Duration = Duration::from_secs(5);
const DEFAULT_MIN_IDLE_MS: usize = 60_000;
const DEFAULT_MAX_DELIVERIES: usize = 5;

#[derive(Debug, Error)]
enum ConsumeError {
    #[error("[Technical] {0}")]
    Store(#[from] StoreError),

    #[error("[Technical] {0}")]
    Valkey(#[from] redis::RedisError),

    #[error("[Invalid] {0}")]
    Invalid(String),
}

/// 后台消费者：把 `shop.events` 应用到 `shop_visibility` 投影。
pub async fn run(db: DatabaseConnection, valkey_url: String) {
    let min_idle_ms = env_usize("SHOP_EVENT_MIN_IDLE_MS", DEFAULT_MIN_IDLE_MS);
    let max_deliveries = env_usize("SHOP_EVENT_MAX_DELIVERIES", DEFAULT_MAX_DELIVERIES);
    let mut connection = connect(&valkey_url).await;
    let mut group_ready = false;
    let mut last_recovery = Instant::now();

    loop {
        if connection.is_none() {
            connection = connect(&valkey_url).await;
            group_ready = false;
        }

        if let Some(connection) = connection.as_mut() {
            if !group_ready {
                match ensure_group(connection).await {
                    Ok(()) => group_ready = true,
                    Err(err) => tracing::error!(error = %err, "创建消费者组失败"),
                }
            }

            if group_ready {
                match consume_batch(&db, connection).await {
                    Ok(0) => {}
                    Ok(count) => tracing::info!(count, "shop 事件已应用"),
                    Err(err) => tracing::error!(error = %err, "消费 shop.events 失败"),
                }

                if last_recovery.elapsed() >= RECOVERY_INTERVAL {
                    match recover_pending(&db, connection, min_idle_ms, max_deliveries).await {
                        Ok(0) => {}
                        Ok(count) => tracing::info!(count, "pending 消息已重试"),
                        Err(err) => tracing::error!(error = %err, "重试 pending 消息失败"),
                    }
                    last_recovery = Instant::now();
                }
            }
        }

        tokio::time::sleep(POLL_INTERVAL).await;
    }
}

async fn connect(valkey_url: &str) -> Option<ConnectionManager> {
    let client = match redis::Client::open(valkey_url) {
        Ok(client) => client,
        Err(err) => {
            tracing::error!(error = %err, "Valkey 地址不正确");
            return None;
        }
    };

    match client.get_connection_manager().await {
        Ok(connection) => Some(connection),
        Err(err) => {
            tracing::error!(error = %err, "连接 Valkey 失败，稍后重试");
            None
        }
    }
}

async fn ensure_group(connection: &mut ConnectionManager) -> Result<(), redis::RedisError> {
    let result: redis::RedisResult<()> = redis::cmd("XGROUP")
        .arg("CREATE")
        .arg(STREAM_NAME)
        .arg(GROUP_NAME)
        .arg("0")
        .arg("MKSTREAM")
        .query_async(connection)
        .await;

    match result {
        Ok(()) => {
            tracing::info!(group = GROUP_NAME, "消费者组已创建");
            Ok(())
        }
        Err(err) if err.to_string().contains("BUSYGROUP") => Ok(()),
        Err(err) => Err(err),
    }
}

async fn consume_batch(
    db: &DatabaseConnection,
    connection: &mut ConnectionManager,
) -> Result<usize, ConsumeError> {
    let options = StreamReadOptions::default()
        .group(GROUP_NAME, CONSUMER_NAME)
        .count(BATCH_SIZE);

    let reply: Option<StreamReadReply> = connection
        .xread_options(&[STREAM_NAME], &[">"], &options)
        .await?;

    let Some(reply) = reply else {
        return Ok(0);
    };

    let mut processed = 0;

    for key in reply.keys {
        for message in key.ids {
            match apply_message(db, &message).await {
                Ok(()) => {
                    ack(connection, &message.id).await?;
                    processed += 1;
                }
                Err(err) => {
                    tracing::error!(
                        message_id = %message.id,
                        error = %err,
                        "shop 事件处理失败，保持未确认"
                    );
                }
            }
        }
    }

    Ok(processed)
}

async fn apply_message(db: &DatabaseConnection, message: &StreamId) -> Result<(), ConsumeError> {
    let shop_id_raw = field(&message.map, "shop_id")?;
    let shop_id = Uuid::parse_str(&shop_id_raw)
        .map_err(|_| ConsumeError::Invalid(format!("shop_id 格式不正确：{shop_id_raw}")))?;

    let status = field(&message.map, "status")?;
    if status != "active" && status != "frozen" {
        return Err(ConsumeError::Invalid(format!("未知 status：{status}")));
    }

    let event_seq_raw = field(&message.map, "event_seq")?;
    let event_seq = event_seq_raw
        .parse::<i64>()
        .map_err(|_| ConsumeError::Invalid(format!("event_seq 格式不正确：{event_seq_raw}")))?;

    shop_visibility::upsert(db, shop_id, &status, event_seq).await?;

    tracing::info!(
        message_id = %message.id,
        %shop_id,
        %status,
        event_seq,
        "shop_visibility 已更新"
    );

    Ok(())
}

fn field(map: &HashMap<String, redis::Value>, name: &str) -> Result<String, ConsumeError> {
    let value = map
        .get(name)
        .ok_or_else(|| ConsumeError::Invalid(format!("缺少字段：{name}")))?;

    redis::from_redis_value::<String>(value.clone())
        .map_err(|_| ConsumeError::Invalid(format!("字段 {name} 不是字符串")))
}

async fn ack(
    connection: &mut ConnectionManager,
    message_id: &str,
) -> Result<(), redis::RedisError> {
    let _: i64 = redis::cmd("XACK")
        .arg(STREAM_NAME)
        .arg(GROUP_NAME)
        .arg(message_id)
        .query_async(connection)
        .await?;

    Ok(())
}

async fn recover_pending(
    db: &DatabaseConnection,
    connection: &mut ConnectionManager,
    min_idle_ms: usize,
    max_deliveries: usize,
) -> Result<usize, ConsumeError> {
    let pending: StreamPendingCountReply = connection
        .xpending_count(STREAM_NAME, GROUP_NAME, "-", "+", CLAIM_BATCH)
        .await?;

    let mut handled = 0;

    for entry in pending.ids {
        if entry.last_delivered_ms < min_idle_ms {
            continue;
        }

        let claimed: StreamClaimReply = connection
            .xclaim(
                STREAM_NAME,
                GROUP_NAME,
                CONSUMER_NAME,
                min_idle_ms,
                &[entry.id.as_str()],
            )
            .await?;

        for message in claimed.ids {
            let attempts = entry.times_delivered;

            if attempts >= max_deliveries {
                dead_letter(connection, &message, attempts).await?;
                ack(connection, &message.id).await?;
                tracing::error!(
                    message_id = %message.id,
                    attempts,
                    "消息超过最大投递次数，已移入死信"
                );
                continue;
            }

            match apply_message(db, &message).await {
                Ok(()) => {
                    ack(connection, &message.id).await?;
                    handled += 1;
                }
                Err(err) => {
                    tracing::error!(
                        message_id = %message.id,
                        attempts,
                        error = %err,
                        "重试仍失败，保持未确认"
                    );
                }
            }
        }
    }

    Ok(handled)
}

async fn dead_letter(
    connection: &mut ConnectionManager,
    message: &StreamId,
    attempts: usize,
) -> Result<(), redis::RedisError> {
    let _: String = redis::cmd("XADD")
        .arg(DEAD_STREAM_NAME)
        .arg("*")
        .arg("original_id")
        .arg(&message.id)
        .arg("attempts")
        .arg(attempts.to_string())
        .arg("shop_id")
        .arg(optional_field(&message.map, "shop_id"))
        .arg("status")
        .arg(optional_field(&message.map, "status"))
        .arg("event_seq")
        .arg(optional_field(&message.map, "event_seq"))
        .query_async(connection)
        .await?;

    Ok(())
}

fn optional_field(map: &HashMap<String, redis::Value>, name: &str) -> String {
    map.get(name)
        .and_then(|value| redis::from_redis_value::<String>(value.clone()).ok())
        .unwrap_or_default()
}

fn env_usize(name: &str, default: usize) -> usize {
    std::env::var(name)
        .ok()
        .and_then(|value| value.parse().ok())
        .unwrap_or(default)
}
