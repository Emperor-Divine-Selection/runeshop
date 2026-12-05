use std::time::Duration;

use redis::aio::ConnectionManager;
use sea_orm::DatabaseConnection;
use thiserror::Error;

use crate::store::error::StoreError;
use crate::store::outbox;

const STREAM_NAME: &str = "shop.events";
const BATCH_SIZE: u64 = 100;
const POLL_INTERVAL: Duration = Duration::from_millis(500);

#[derive(Debug, Error)]
enum PublishError {
    #[error("[Technical] {0}")]
    Store(#[from] StoreError),

    #[error("[Technical] {0}")]
    Valkey(#[from] redis::RedisError),
}

/// 后台发布任务：把 outbox 里未发布的事件送到 Valkey Stream。
pub async fn run(db: DatabaseConnection, valkey_url: String) {
    let mut connection = connect(&valkey_url).await;

    loop {
        if connection.is_none() {
            connection = connect(&valkey_url).await;
        }

        if let Some(connection) = connection.as_mut() {
            match publish_batch(&db, connection).await {
                Ok(0) => {}
                Ok(count) => tracing::info!(count, "outbox 事件已发布"),
                Err(err) => tracing::error!(error = %err, "outbox 发布失败"),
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

async fn publish_batch(
    db: &DatabaseConnection,
    connection: &mut ConnectionManager,
) -> Result<usize, PublishError> {
    let events = outbox::list_unpublished(db, BATCH_SIZE).await?;
    if events.is_empty() {
        return Ok(0);
    }

    let mut published_ids = Vec::with_capacity(events.len());

    for event in &events {
        let Some(status) = event.payload.get("status").and_then(|value| value.as_str()) else {
            tracing::error!(
                event_id = %event.event_id,
                "outbox 事件缺少 status，保持未发布"
            );
            continue;
        };

        let mut command = redis::cmd("XADD");
        command.arg(STREAM_NAME).arg("*");
        command
            .arg("event_id")
            .arg(event.event_id.to_string())
            .arg("event_type")
            .arg(&event.event_type)
            .arg("shop_id")
            .arg(event.aggregate_id.to_string())
            .arg("status")
            .arg(status)
            .arg("event_seq")
            .arg(event.id.to_string())
            .arg("occurred_at")
            .arg(event.created_at.to_rfc3339());

        let message_id: String = command.query_async(connection).await?;
        tracing::debug!(
            message_id,
            event_id = %event.event_id,
            "outbox 事件已发送"
        );

        published_ids.push(event.id);
    }

    outbox::mark_published(db, &published_ids).await?;
    Ok(published_ids.len())
}
