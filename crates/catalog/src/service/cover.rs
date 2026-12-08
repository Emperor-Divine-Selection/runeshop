use media::{MediaError, MediaKind, MediaStore};
use sea_orm::ConnectionTrait;
use uuid::Uuid;

use crate::service::error::ServiceError;
use crate::service::media_upload;

/// 上传商品图：先查当日额度，再上传并记账。
///
/// 记账失败会把刚上传的对象删掉，避免留下无主对象。
pub async fn upload_product_image<C: ConnectionTrait>(
    db: &C,
    media: &MediaStore,
    shop_id: Uuid,
    merchant_id: Uuid,
    bytes: Vec<u8>,
) -> Result<(String, String), ServiceError> {
    let size_bytes = bytes.len();
    media_upload::ensure_quota(db, shop_id, size_bytes).await?;

    let (key, url) = upload_cover(media, shop_id, bytes).await?;
    if let Err(err) = media_upload::record(db, shop_id, merchant_id, &key, size_bytes).await {
        if let Err(cleanup_err) = media.delete(&key).await {
            tracing::error!(
                object_key = %key,
                error = %cleanup_err,
                "记录媒体上传失败后，清理新对象也失败"
            );
        }
        return Err(err);
    }

    Ok((key, url))
}

/// 上传商品封面，返回 `(key, public_url)`。
pub async fn upload_cover(
    media: &MediaStore,
    shop_id: Uuid,
    bytes: Vec<u8>,
) -> Result<(String, String), ServiceError> {
    let key = media
        .upload_image(MediaKind::product_image(shop_id), bytes)
        .await
        .map_err(to_service_error)?;

    let url = media.public_url(&key);
    Ok((key, url))
}

fn to_service_error(err: MediaError) -> ServiceError {
    match &err {
        MediaError::TooLarge { .. } | MediaError::InvalidImage(_) => {
            ServiceError::InvalidParams(err.user_message())
        }
        MediaError::Config(_) | MediaError::Storage(_) => {
            tracing::error!(error = %err, "保存商品封面失败");
            ServiceError::Internal("商品封面保存失败".to_owned())
        }
    }
}
