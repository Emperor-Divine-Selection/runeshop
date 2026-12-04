use axum::extract::State;
use serde::{Deserialize, Serialize};

use crate::{
    grpc::{SetMerchantPasswordRequest, SubmitMerchantApplicationRequest},
    state::GatewayState,
    transport::error::ApiError,
    transport::extract::ApiJson,
    transport::response::Envelope,
};

#[derive(Deserialize)]
pub struct SetPasswordBody {
    pub token: String,
    pub password: String,
}

/// 邀请链接设密：**公开接口**，token 本身就是凭据。
///
/// 成功只回 `code: 0` —— 不自动登录，商户回到登录页用新密码登录
/// （和 register 不自动登录是同一条纪律，§7）。
pub async fn setup_password(
    State(state): State<GatewayState>,
    ApiJson(body): ApiJson<SetPasswordBody>,
) -> Result<Envelope<()>, ApiError> {
    let mut client = state.identity.clone();

    let reply = client
        .set_merchant_password(SetMerchantPasswordRequest {
            token: body.token,
            password: body.password,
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

#[derive(Deserialize)]
pub struct SubmitApplicationBody {
    pub shop_name: String,
    pub username: String,
    pub email: String,
}

#[derive(Serialize)]
pub struct SubmitApplicationReply {
    pub id: String,
}

/// 提交入驻申请：**公开接口**。
///
/// 申请人还没有商户账号，所以这条路由不挂 auth 中间件（§11.4）。
/// 申请单不存密码；审批通过后由邀请链接设密（邮件通道待建）。
pub async fn submit_application(
    State(state): State<GatewayState>,
    ApiJson(body): ApiJson<SubmitApplicationBody>,
) -> Result<Envelope<SubmitApplicationReply>, ApiError> {
    let mut client = state.identity.clone();

    let reply = client
        .submit_merchant_application(SubmitMerchantApplicationRequest {
            shop_name: body.shop_name,
            username: body.username,
            email: body.email,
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

    Ok(Envelope::created(SubmitApplicationReply { id: reply.id }))
}
