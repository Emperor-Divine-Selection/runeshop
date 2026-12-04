use axum::{Extension, extract::State};
use serde::Serialize;

use crate::{
    grpc::{DeleteAvatarRequest, UploadAvatarRequest},
    middleware::CurrentUser,
    state::GatewayState,
    transport::error::ApiError,
    transport::extract::ApiBytes,
    transport::response::Envelope,
};

#[derive(Serialize)]
pub struct AvatarReply {
    pub avatar_url: String,
}

/// 上传 / 替换头像：请求体是原始图片字节，user_id 只从 token 取（§9.1）。
pub async fn upload_avatar(
    State(state): State<GatewayState>,
    Extension(current): Extension<CurrentUser>,
    ApiBytes(bytes): ApiBytes,
) -> Result<Envelope<AvatarReply>, ApiError> {
    let mut client = state.identity.clone();

    let reply = client
        .upload_customer_avatar(UploadAvatarRequest {
            user_id: current.id,
            image: bytes.to_vec(),
        })
        .await?
        .into_inner();

    let Some(status) = reply.status else {
        return Err(ApiError::internal(
            "身份服务（identity）返回的数据缺少状态字段（status）",
        ));
    };
    if status.code != 0 {
        return Ok(Envelope::business(status));
    }

    Ok(Envelope::ok(AvatarReply {
        avatar_url: reply.avatar_url,
    }))
}

/// 删除头像：user_id 只从 token 取（§9.1）。
pub async fn delete_avatar(
    State(state): State<GatewayState>,
    Extension(current): Extension<CurrentUser>,
) -> Result<Envelope<()>, ApiError> {
    let mut client = state.identity.clone();

    let reply = client
        .delete_customer_avatar(DeleteAvatarRequest {
            user_id: current.id,
        })
        .await?
        .into_inner();

    let Some(status) = reply.status else {
        return Err(ApiError::internal(
            "身份服务（identity）返回的数据缺少状态字段（status）",
        ));
    };
    if status.code != 0 {
        return Ok(Envelope::business(status));
    }

    Ok(Envelope::ok(()))
}
