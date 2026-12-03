use axum::{
    Extension,
    extract::{Path, State},
    http::{
        HeaderMap,
        header::{SET_COOKIE, USER_AGENT},
    },
};
use axum_extra::extract::CookieJar;
use common::code::ApiCode;
use common::response::Meta;
use common::role::Role;
use serde::{Deserialize, Serialize};

use crate::{
    grpc::{
        ApplicationStatus as ProtoApplicationStatus, ApproveMerchantApplicationRequest,
        BusinessStatus, ChangeOperatorPasswordRequest, DeleteAvatarRequest, GetOperatorRequest,
        ListMerchantApplicationsRequest, ListUnactivatedMerchantsRequest, LoginOperatorRequest,
        LogoutRequest, MerchantApplication as ProtoApplication, RejectMerchantApplicationRequest,
        ResendMerchantInviteRequest, UpdateOperatorProfileRequest, UploadAvatarRequest,
        attach_client_ip, attach_user_agent,
    },
    middleware::CurrentUser,
    state::GatewayState,
    transport::client_ip::ClientIp,
    transport::cookie::{build_clear_cookie, build_session_cookie, session_cookie_name},
    transport::error::ApiError,
    transport::extract::{ApiBytes, ApiJson, ApiQuery},
    transport::response::Envelope,
};

#[derive(Deserialize)]
pub struct LoginBody {
    pub username: String,
    pub password: String,
}

/// 运营登录：成功只回 `code: 0`，凭据在 `session_operator` Cookie 里。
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

    let mut request = tonic::Request::new(LoginOperatorRequest {
        username: body.username,
        password: body.password,
    });
    attach_client_ip(&mut request, ip);
    attach_user_agent(&mut request, user_agent);

    let reply = client.login_operator(request).await?.into_inner();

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

    let value = build_session_cookie(Role::Operator, reply.token, state.session_ttl_seconds)?;

    Ok(Envelope::ok(()).header(SET_COOKIE, value))
}

pub async fn logout(
    State(state): State<GatewayState>,
    jar: CookieJar,
) -> Result<Envelope<()>, ApiError> {
    // 1. 先把「清 Cookie」准备好 —— 客户端的登出不等缓存
    let value = build_clear_cookie(Role::Operator)?;

    // 2. 服务端 session 丢到后台删：不阻塞响应，失败只记日志
    if let Some(token) = jar
        .get(session_cookie_name(Role::Operator))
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

#[derive(Serialize)]
pub struct MeReply {
    pub id: String,
    pub username: String,
    pub email: String,
    pub role: String,
    pub permissions: Vec<String>,
    pub nickname: String,
    pub avatar_url: String,
}

pub async fn me(
    State(state): State<GatewayState>,
    Extension(current): Extension<CurrentUser>,
) -> Result<Envelope<MeReply>, ApiError> {
    let mut client = state.identity.clone();

    let reply = client
        .get_operator(GetOperatorRequest {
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
        permissions: reply.permissions,
        nickname: reply.nickname,
        avatar_url: reply.avatar_url,
    }))
}

#[derive(Serialize)]
pub struct AvatarReply {
    pub avatar_url: String,
}

/// 上传 / 替换头像：user_id 只从 token 取（§9.1）。
pub async fn upload_avatar(
    State(state): State<GatewayState>,
    Extension(current): Extension<CurrentUser>,
    ApiBytes(bytes): ApiBytes,
) -> Result<Envelope<AvatarReply>, ApiError> {
    let mut client = state.identity.clone();

    let reply = client
        .upload_operator_avatar(UploadAvatarRequest {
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
        .delete_operator_avatar(DeleteAvatarRequest {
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

const DEFAULT_PAGE_SIZE: u32 = 20;

#[derive(Deserialize)]
pub struct ApplicationListQuery {
    /// `pending` / `approved` / `rejected`；缺省或空串 = 全部
    pub status: Option<String>,
    pub page: Option<u32>,
    pub page_size: Option<u32>,
}

#[derive(Serialize)]
pub struct ApplicationReply {
    pub id: String,
    pub shop_name: String,
    pub username: String,
    pub email: String,
    pub status: String,
    pub review_note: String,
    pub created_at: String,
    /// 空串 = 未审核
    pub reviewed_at: String,
}

/// 待审列表。`data` 只放申请单，分页进 `meta`（§5）。
pub async fn list_applications(
    State(state): State<GatewayState>,
    ApiQuery(query): ApiQuery<ApplicationListQuery>,
) -> Result<Envelope<Vec<ApplicationReply>>, ApiError> {
    let status = match parse_status(query.status.as_deref()) {
        Ok(status) => status,
        Err(message) => return Ok(Envelope::business(invalid_params(message))),
    };

    let mut client = state.identity.clone();

    let reply = client
        .list_merchant_applications(ListMerchantApplicationsRequest {
            status,
            page: query.page.unwrap_or(1),
            page_size: query.page_size.unwrap_or(DEFAULT_PAGE_SIZE),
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

    let meta = Meta {
        total: Some(reply.total),
        page: Some(reply.page as u64),
        page_size: Some(reply.page_size as u64),
    };

    Ok(Envelope::ok_with_meta(
        reply.applications.into_iter().map(to_reply).collect(),
        meta,
    ))
}

#[derive(Serialize)]
pub struct ApproveReply {
    pub merchant_id: String,
}

/// 审批通过：`reviewer_id` 只能来自 token（§9.1）。
pub async fn approve_application(
    State(state): State<GatewayState>,
    Extension(current): Extension<CurrentUser>,
    Path(application_id): Path<String>,
) -> Result<Envelope<ApproveReply>, ApiError> {
    let mut client = state.identity.clone();

    let reply = client
        .approve_merchant_application(ApproveMerchantApplicationRequest {
            application_id,
            reviewer_id: current.id,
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

    Ok(Envelope::ok(ApproveReply {
        merchant_id: reply.merchant_id,
    }))
}

#[derive(Deserialize)]
pub struct RejectBody {
    pub note: String,
}

/// 审批拒绝：拒绝原因必填（identity 侧校验）。
pub async fn reject_application(
    State(state): State<GatewayState>,
    Extension(current): Extension<CurrentUser>,
    Path(application_id): Path<String>,
    ApiJson(body): ApiJson<RejectBody>,
) -> Result<Envelope<()>, ApiError> {
    let mut client = state.identity.clone();

    let reply = client
        .reject_merchant_application(RejectMerchantApplicationRequest {
            application_id,
            reviewer_id: current.id,
            note: body.note,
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

/// 查询参数里的状态字符串 → proto 枚举。空串 / 缺省 = 全部。
fn parse_status(raw: Option<&str>) -> Result<i32, String> {
    match raw {
        None | Some("") => Ok(ProtoApplicationStatus::Unspecified as i32),
        Some("pending") => Ok(ProtoApplicationStatus::Pending as i32),
        Some("approved") => Ok(ProtoApplicationStatus::Approved as i32),
        Some("rejected") => Ok(ProtoApplicationStatus::Rejected as i32),
        Some(other) => Err(format!(
            "状态值不正确：{other}。只能是 pending（待审核）、approved（已通过）、rejected（已拒绝）"
        )),
    }
}

fn status_label(value: i32) -> &'static str {
    match ProtoApplicationStatus::try_from(value) {
        Ok(ProtoApplicationStatus::Pending) => "pending",
        Ok(ProtoApplicationStatus::Approved) => "approved",
        Ok(ProtoApplicationStatus::Rejected) => "rejected",
        _ => "unspecified",
    }
}

fn to_reply(application: ProtoApplication) -> ApplicationReply {
    ApplicationReply {
        id: application.id,
        shop_name: application.shop_name,
        username: application.username,
        email: application.email,
        status: status_label(application.status).to_owned(),
        review_note: application.review_note,
        created_at: application.created_at,
        reviewed_at: application.reviewed_at,
    }
}

fn invalid_params(message: String) -> BusinessStatus {
    BusinessStatus {
        code: ApiCode::InvalidParams as i32,
        message,
    }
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
        .update_operator_profile(UpdateOperatorProfileRequest {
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

    let mut request = tonic::Request::new(ChangeOperatorPasswordRequest {
        user_id: current.id,
        old_password: body.old_password,
        new_password: body.new_password,
    });
    attach_client_ip(&mut request, ip);

    let reply = client.change_operator_password(request).await?.into_inner();

    let Some(status) = reply.status else {
        return Err(ApiError::internal(
            "身份服务（identity）返回的数据缺少状态字段（status）",
        ));
    };
    if status.code != 0 {
        return Ok(Envelope::business(status));
    }

    let value = build_clear_cookie(Role::Operator)?;
    Ok(Envelope::ok(()).header(SET_COOKIE, value))
}

#[derive(Deserialize)]
pub struct MerchantListQuery {
    pub page: Option<u32>,
    pub page_size: Option<u32>,
}

#[derive(Serialize)]
pub struct UnactivatedMerchantReply {
    pub id: String,
    pub shop_name: String,
    pub username: String,
    pub email: String,
    pub created_at: String,
}

/// 已通过审批、还没设密的商户（重发邀请用）。
pub async fn list_unactivated_merchants(
    State(state): State<GatewayState>,
    ApiQuery(query): ApiQuery<MerchantListQuery>,
) -> Result<Envelope<Vec<UnactivatedMerchantReply>>, ApiError> {
    let mut client = state.identity.clone();

    let reply = client
        .list_unactivated_merchants(ListUnactivatedMerchantsRequest {
            page: query.page.unwrap_or(1),
            page_size: query.page_size.unwrap_or(DEFAULT_PAGE_SIZE),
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

    let meta = Meta {
        total: Some(reply.total),
        page: Some(reply.page as u64),
        page_size: Some(reply.page_size as u64),
    };

    Ok(Envelope::ok_with_meta(
        reply
            .merchants
            .into_iter()
            .map(|merchant| UnactivatedMerchantReply {
                id: merchant.id,
                shop_name: merchant.shop_name,
                username: merchant.username,
                email: merchant.email,
                created_at: merchant.created_at,
            })
            .collect(),
        meta,
    ))
}

/// 重发邀请：旧 token 立即失效，再发一封新邮件。
pub async fn resend_invite(
    State(state): State<GatewayState>,
    Path(merchant_id): Path<String>,
) -> Result<Envelope<()>, ApiError> {
    let mut client = state.identity.clone();

    let reply = client
        .resend_merchant_invite(ResendMerchantInviteRequest { merchant_id })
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
