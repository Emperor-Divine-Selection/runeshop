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
use tonic::metadata::MetadataValue;

use crate::{
    grpc::catalog::CreateProductRequest,
    grpc::{
        BusinessStatus, ChangeMerchantPasswordRequest, DeleteAvatarRequest, GetMerchantRequest,
        LoginMerchantRequest, LogoutRequest, SetMerchantPasswordRequest,
        SubmitMerchantApplicationRequest, UpdateMerchantProfileRequest, UploadAvatarRequest,
        attach_client_ip, attach_user_agent,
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
pub struct LoginBody {
    pub username: String,
    pub password: String,
}

/// 商户登录：成功只回 `code: 0`，凭据在 `session_merchant` Cookie 里。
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

    let mut request = tonic::Request::new(LoginMerchantRequest {
        username: body.username,
        password: body.password,
    });
    attach_client_ip(&mut request, ip);
    attach_user_agent(&mut request, user_agent);

    let reply = client.login_merchant(request).await?.into_inner();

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

    let value = build_session_cookie(Role::Merchant, reply.token, state.session_ttl_seconds)?;

    Ok(Envelope::ok(()).header(SET_COOKIE, value))
}

pub async fn logout(
    State(state): State<GatewayState>,
    jar: CookieJar,
) -> Result<Envelope<()>, ApiError> {
    // 1. 先把「清 Cookie」准备好 —— 客户端的登出不等缓存
    let value = build_clear_cookie(Role::Merchant)?;

    // 2. 服务端 session 丢到后台删：不阻塞响应，失败只记日志
    if let Some(token) = jar
        .get(session_cookie_name(Role::Merchant))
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
    pub nickname: String,
    pub avatar_url: String,
    pub shop_id: String,
    pub shop_name: String,
    pub permissions: Vec<String>,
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
        .upload_merchant_avatar(UploadAvatarRequest {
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
        .delete_merchant_avatar(DeleteAvatarRequest {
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
pub struct CreateProductBody {
    pub name: String,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub cover_image_key: Option<String>,
}

#[derive(Serialize)]
pub struct ProductReply {
    pub id: String,
    pub shop_id: String,
    pub name: String,
    pub description: String,
    pub cover_image_key: String,
    pub status: String,
    pub created_at: String,
    pub updated_at: String,
}

/// 创建商品：shop_id 从 identity 查，商品字段写进 catalog。
///
/// 权限中间件已经查过一次 GetMerchant；这里为了拿 shop_id 再查一次，
/// 以后可以把 shop_id 放进 CurrentUser，省掉这一跳。
pub async fn create_product(
    State(state): State<GatewayState>,
    Extension(current): Extension<CurrentUser>,
    ApiJson(body): ApiJson<CreateProductBody>,
) -> Result<Envelope<ProductReply>, ApiError> {
    let mut identity = state.identity.clone();

    let merchant = identity
        .get_merchant(GetMerchantRequest {
            user_id: current.id.clone(),
        })
        .await?
        .into_inner();

    let Some(status) = merchant.status else {
        return Err(ApiError::internal(
            "身份服务（identity）返回的数据缺少状态字段（status）",
        ));
    };
    if status.code != 0 {
        return Ok(Envelope::business(status));
    }

    let mut request = tonic::Request::new(CreateProductRequest {
        name: body.name,
        description: body.description.unwrap_or_default(),
        cover_image_key: body.cover_image_key.unwrap_or_default(),
    });

    let shop_id = MetadataValue::try_from(merchant.shop_id.as_str())
        .map_err(|_| ApiError::internal("店铺编号无法写入 gRPC metadata"))?;
    request
        .metadata_mut()
        .insert(common::metadata::SHOP_ID, shop_id);

    let merchant_id = MetadataValue::try_from(current.id.as_str())
        .map_err(|_| ApiError::internal("商户编号无法写入 gRPC metadata"))?;
    request
        .metadata_mut()
        .insert(common::metadata::MERCHANT_ID, merchant_id);

    let mut catalog = state.catalog.clone();
    let reply = catalog.create_product(request).await?.into_inner();

    let Some(status) = reply.status else {
        return Err(ApiError::internal(
            "商品服务（catalog）返回的数据缺少状态字段（status）",
        ));
    };
    if status.code != 0 {
        return Ok(Envelope::business(BusinessStatus {
            code: status.code,
            message: status.message,
        }));
    }

    Ok(Envelope::ok(ProductReply {
        id: reply.id,
        shop_id: reply.shop_id,
        name: reply.name,
        description: reply.description,
        cover_image_key: reply.cover_image_key,
        status: reply.product_status,
        created_at: reply.created_at,
        updated_at: reply.updated_at,
    }))
}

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

    let mut request = tonic::Request::new(ChangeMerchantPasswordRequest {
        user_id: current.id,
        old_password: body.old_password,
        new_password: body.new_password,
    });
    attach_client_ip(&mut request, ip);

    let reply = client.change_merchant_password(request).await?.into_inner();

    let Some(status) = reply.status else {
        return Err(ApiError::internal(
            "身份服务（identity）返回的数据缺少状态字段（status）",
        ));
    };
    if status.code != 0 {
        return Ok(Envelope::business(status));
    }

    let value = build_clear_cookie(Role::Merchant)?;
    Ok(Envelope::ok(()).header(SET_COOKIE, value))
}
