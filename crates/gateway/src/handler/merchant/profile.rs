use axum::{Extension, extract::State};
use serde::{Deserialize, Serialize};

use crate::{
    grpc::{GetMerchantRequest, UpdateMerchantProfileRequest},
    middleware::CurrentUser,
    state::GatewayState,
    transport::error::ApiError,
    transport::extract::ApiJson,
    transport::response::Envelope,
};

#[derive(Serialize)]
pub struct MeReply {
    pub id: String,
    pub username: String,
    pub email: String,
    pub role: String,
    pub nickname: String,
    pub avatar_url: String,
    pub shop_id: String,
    pub shop_name: String,
    pub permissions: Vec<String>,
    pub must_change_password: bool,
}

pub async fn me(
    State(state): State<GatewayState>,
    Extension(current): Extension<CurrentUser>,
) -> Result<Envelope<MeReply>, ApiError> {
    let mut client = state.identity.clone();

    let reply = client
        .get_merchant(GetMerchantRequest {
            user_id: current.id, // ← 只能来自 token（§9.1）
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

    Ok(Envelope::ok(MeReply {
        id: reply.id,
        username: reply.username,
        email: reply.email,
        role: current.role.as_str().to_owned(),
        shop_id: reply.shop_id,
        shop_name: reply.shop_name,
        permissions: reply.permissions,
        nickname: reply.nickname,
        avatar_url: reply.avatar_url,
        must_change_password: reply.must_change_password,
    }))
}

#[derive(Deserialize)]
pub struct UpdateProfileBody {
    pub nickname: String,
}

#[derive(Serialize)]
pub struct UpdateProfileReply {
    pub nickname: String,
}

/// 更新昵称：user_id 只从 token 取（§9.1）。
pub async fn update_profile(
    State(state): State<GatewayState>,
    Extension(current): Extension<CurrentUser>,
    ApiJson(body): ApiJson<UpdateProfileBody>,
) -> Result<Envelope<UpdateProfileReply>, ApiError> {
    let mut client = state.identity.clone();

    let reply = client
        .update_merchant_profile(UpdateMerchantProfileRequest {
            user_id: current.id,
            nickname: body.nickname,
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

    Ok(Envelope::ok(UpdateProfileReply {
        nickname: reply.nickname,
    }))
}
