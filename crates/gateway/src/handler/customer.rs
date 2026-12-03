use axum::{
    Extension,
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
        ChangeCustomerPasswordRequest, DeleteAvatarRequest, GetCustomerRequest,
        LoginCustomerRequest, LogoutRequest, RegisterCustomerRequest, UpdateCustomerProfileRequest,
        UploadAvatarRequest, attach_client_ip, attach_user_agent,
    },
    middleware::CurrentUser,
    state::GatewayState,
    transport::client_ip::ClientIp,
    transport::cookie::{build_clear_cookie, build_session_cookie, session_cookie_name},
    transport::error::ApiError,
    transport::extract::{ApiBytes, ApiJson},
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
