use axum::{
    extract::State,
    http::{
        HeaderMap,
        header::{SET_COOKIE, USER_AGENT},
    },
};
use axum_extra::extract::CookieJar;
use common::role::Role;
use serde::{Deserialize, Serialize};

use crate::{
    grpc::{
        LoginCustomerRequest, LogoutRequest, RegisterCustomerRequest, attach_client_ip,
        attach_user_agent,
    },
    state::GatewayState,
    transport::client_ip::ClientIp,
    transport::cookie::{build_clear_cookie, build_session_cookie, session_cookie_name},
    transport::error::ApiError,
    transport::extract::ApiJson,
    transport::response::Envelope,
};

#[derive(Deserialize)]
pub struct RegisterBody {
    pub username: String,
    pub password: String,
    pub email: String,
}

#[derive(Serialize)]
pub struct RegisterReply {
    pub id: String,
    pub username: String,
    pub email: String,
}

pub async fn register(
    State(state): State<GatewayState>,
    ApiJson(body): ApiJson<RegisterBody>,
) -> Result<Envelope<RegisterReply>, ApiError> {
    let mut client = state.identity.clone();

    let reply = client
        .register_customer(RegisterCustomerRequest {
            username: body.username,
            password: body.password,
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

    Ok(Envelope::created(RegisterReply {
        id: reply.id,
        username: reply.username,
        email: reply.email,
    }))
}

#[derive(Deserialize)]
pub struct LoginBody {
    pub username: String,
    pub password: String,
}

/// 登录成功只回 `code: 0`（`data: null`）—— 凭据在 Set-Cookie 里。
///
/// 用户信息一律由 `/customer/auth/me` 提供：那是唯一入口，登录不再复制一份
/// （否则同一个状态有两个来源，迟早漂移）。
pub async fn login(
    State(state): State<GatewayState>,
    ClientIp(ip): ClientIp,
    headers: HeaderMap,
    ApiJson(body): ApiJson<LoginBody>,
) -> Result<Envelope<()>, ApiError> {
    let mut client = state.identity.clone();

    let user_agent = headers
        .get(USER_AGENT)
        .and_then(|value| value.to_str().ok());

    let mut request = tonic::Request::new(LoginCustomerRequest {
        username: body.username,
        password: body.password,
    });
    attach_client_ip(&mut request, ip);
    attach_user_agent(&mut request, user_agent);

    let reply = client.login_customer(request).await?.into_inner();

    let Some(status) = reply.status else {
        return Err(ApiError::internal(
            "身份服务（identity）返回的数据缺少状态字段（status）",
        ));
    };
    if status.code != 0 {
        return Ok(Envelope::business(status));
    }

    if reply.token.is_empty() {
        return Err(ApiError::internal(
            "身份服务（identity）没有返回登录凭证（token）",
        ));
    }

    let value = build_session_cookie(Role::Customer, reply.token, state.session_ttl_seconds)?;

    Ok(Envelope::ok(()).header(SET_COOKIE, value))
}

pub async fn logout(
    State(state): State<GatewayState>,
    jar: CookieJar,
) -> Result<Envelope<()>, ApiError> {
    // 1. 先把「清 Cookie」准备好 —— 客户端的登出不等缓存
    let value = build_clear_cookie(Role::Customer)?;

    // 2. 服务端 session 丢到后台删：不阻塞响应，失败只记日志
    if let Some(token) = jar
        .get(session_cookie_name(Role::Customer))
        .map(|cookie| cookie.value().to_owned())
    {
        let mut client = state.identity.clone();

        tokio::spawn(async move {
            match client.logout(LogoutRequest { token }).await {
                Ok(response) => match response.into_inner().status {
                    Some(status) if status.code != 0 => {
                        tracing::warn!(
                            code = status.code,
                            message = %status.message,
                            "身份服务（identity）的登出返回业务错误"
                        );
                    }
                    None => tracing::warn!("身份服务（identity）的登出响应缺少状态字段（status）"),
                    Some(_) => {}
                },
                Err(status) => {
                    tracing::error!(
                        grpc_code = ?status.code(),
                        message = status.message(),
                        "调用身份服务（identity）登出失败"
                    );
                }
            }
        });
    }

    // 3. 立即返回：200 + 清 Cookie
    Ok(Envelope::ok(()).header(SET_COOKIE, value))
}
