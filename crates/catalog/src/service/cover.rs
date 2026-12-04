use media::{MediaError, MediaKind, MediaStore};
use uuid::Uuid;

use crate::service::error::ServiceError;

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
