use axum::{Extension, extract::State, http::header::SET_COOKIE};
use common::role::Role;
use serde::Deserialize;

use crate::{
    grpc::{ChangeCustomerPasswordRequest, attach_client_ip},
    middleware::CurrentUser,
    state::GatewayState,
    transport::client_ip::ClientIp,
    transport::cookie::build_clear_cookie,
    transport::error::ApiError,
    transport::extract::ApiJson,
    transport::response::Envelope,
};

#[derive(Deserialize)]
pub struct ChangePasswordBody {
    pub old_password: String,
    pub new_password: String,
}

/// 改密码成功：清 Cookie —— session 版本已 +1，所有旧 token 都失效。
pub async fn change_password(
    State(state): State<GatewayState>,
    Extension(current): Extension<CurrentUser>,
    ClientIp(ip): ClientIp,
    ApiJson(body): ApiJson<ChangePasswordBody>,
) -> Result<Envelope<()>, ApiError> {
    let mut client = state.identity.clone();

    let mut request = tonic::Request::new(ChangeCustomerPasswordRequest {
        user_id: current.id,
        old_password: body.old_password,
        new_password: body.new_password,
    });
    attach_client_ip(&mut request, ip);

    let reply = client.change_customer_password(request).await?.into_inner();

    let Some(status) = reply.status else {
        return Err(ApiError::internal(
            "身份服务（identity）返回的数据缺少状态字段（status）",
        ));
    };
    if status.code != 0 {
        return Ok(Envelope::business(status));
    }

    let value = build_clear_cookie(Role::Customer)?;
    Ok(Envelope::ok(()).header(SET_COOKIE, value))
}
