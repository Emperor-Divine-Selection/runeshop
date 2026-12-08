use std::collections::HashMap;
use std::sync::Arc;

use chrono::{Duration as ChronoDuration, Utc};
use media::MediaStore;
use sea_orm::{ConnectionTrait, DatabaseConnection};
use tokio::time::{Duration, sleep};
use uuid::Uuid;

use crate::service::error::ServiceError;
use crate::store::media_upload::{self, NewMediaUpload};
use crate::store::product_image;

/// 每个店铺每 24 小时最多上传 200 MB 商品图。
pub const DAILY_UPLOAD_LIMIT_BYTES: i64 = 200 * 1024 * 1024;
/// 每个店铺商品图总存储上限 5 GB。
pub const TOTAL_STORAGE_LIMIT_BYTES: i64 = 5 * 1024 * 1024 * 1024;
/// 未消费的上传对象保留 24 小时；超过后由 GC 删除。
const PENDING_TTL_HOURS: i64 = 24;
const GC_INTERVAL: Duration = Duration::from_secs(60 * 60);
const GC_BATCH_SIZE: u64 = 100;

pub async fn ensure_quota<C: ConnectionTrait>(
    db: &C,
    shop_id: Uuid,
    incoming_bytes: usize,
) -> Result<(), ServiceError> {
    let since = (Utc::now() - ChronoDuration::hours(PENDING_TTL_HOURS)).fixed_offset();
    let used = media_upload::bytes_since(db, shop_id, since).await?;

    if used + incoming_bytes as i64 > DAILY_UPLOAD_LIMIT_BYTES {
        return Err(ServiceError::InvalidParams(
            "今日商品图上传额度已用完，请明天再试".to_owned(),
        ));
    }

    let stored = product_image::sum_size_by_shop(db, shop_id).await?;
    let pending = media_upload::pending_bytes(db, shop_id).await?;
    if stored + pending + incoming_bytes as i64 > TOTAL_STORAGE_LIMIT_BYTES {
        return Err(ServiceError::InvalidParams(
            "店铺商品图存储空间已用完".to_owned(),
        ));
    }

    Ok(())
}

pub async fn sizes_for_keys<C: ConnectionTrait>(
    db: &C,
    object_keys: &[String],
) -> Result<HashMap<String, i64>, ServiceError> {
    Ok(media_upload::sizes_for_keys(db, object_keys).await?)
}

pub async fn record<C: ConnectionTrait>(
    db: &C,
    shop_id: Uuid,
    merchant_id: Uuid,
    object_key: &str,
    size_bytes: usize,
) -> Result<(), ServiceError> {
    media_upload::create(
        db,
        NewMediaUpload {
            id: Uuid::now_v7(),
            object_key: object_key.to_owned(),
            shop_id,
            merchant_id,
            size_bytes: size_bytes as i64,
        },
    )
    .await?;

    Ok(())
}

pub async fn consume_keys<C: ConnectionTrait>(
    db: &C,
    object_keys: &[String],
) -> Result<(), ServiceError> {
    media_upload::consume_keys(db, object_keys).await?;
    Ok(())
}

/// 后台任务：删除超过 24 小时仍未被商品引用的上传对象。
pub async fn run_gc(db: DatabaseConnection, media: Arc<MediaStore>) {
    loop {
        let delay = match gc_once(&db, media.as_ref()).await {
            Ok(()) => GC_INTERVAL,
            Err(err) => {
                tracing::error!(error = %err, "媒体上传清理失败");
                Duration::from_secs(60)
            }
        };
        sleep(delay).await;
    }
}

async fn gc_once(db: &DatabaseConnection, media: &MediaStore) -> Result<(), ServiceError> {
    let cutoff = (Utc::now() - ChronoDuration::hours(PENDING_TTL_HOURS)).fixed_offset();
    let pending = media_upload::list_expired_unconsumed(db, cutoff, GC_BATCH_SIZE).await?;
    let mut deleted = 0;

    for row in pending {
        match media.delete(&row.object_key).await {
            Ok(()) => {
                media_upload::delete_by_id(db, row.id).await?;
                deleted += 1;
            }
            Err(err) => {
                tracing::warn!(
                    object_key = %row.object_key,
                    error = %err,
                    "删除未引用媒体对象失败，下轮重试"
                );
            }
        }
    }

    let removed_rows = media_upload::delete_consumed_before(db, cutoff).await?;
    tracing::info!(objects = deleted, rows = removed_rows, "媒体上传清理完成");

    Ok(())
}
