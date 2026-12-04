use axum::{Extension, extract::State};
use serde::{Deserialize, Serialize};

use crate::{
    grpc::{GetCustomerRequest, UpdateCustomerProfileRequest},
    middleware::CurrentUser,
    state::GatewayState,
    transport::error::ApiError,
    transport::extract::ApiJson,
    transport::response::Envelope,
};

/// `/customer/auth/me` 的响应。
///
/// 字段和 §7 的规格一一对应 —— 这是用户信息**唯一**的出口，登录只回 `code: 0`。
#[derive(Serialize)]
pub struct MeReply {
    pub id: String,
    pub username: String,
    pub email: String,
    pub role: String,
    pub nickname: String,
    pub avatar_url: String,
}

pub async fn me(
    State(state): State<GatewayState>,
    Extension(current): Extension<CurrentUser>,
) -> Result<Envelope<MeReply>, ApiError> {
    let mut client = state.identity.clone();

    let reply = client
        .get_customer(GetCustomerRequest {
            user_id: current.id, // ← 只能来自 token，不能来自请求参数（§9.1）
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
        nickname: reply.nickname,
        avatar_url: reply.avatar_url,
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
        .update_customer_profile(UpdateCustomerProfileRequest {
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
