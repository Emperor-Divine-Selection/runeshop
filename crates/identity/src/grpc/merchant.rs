use tonic::{Request, Response, Status};
use uuid::Uuid;

use crate::model::sea_orm_active_enums::MerchantStatus as DomainMerchantStatus;
use crate::service::LoginInput;
use crate::service::avatar;
use crate::service::merchant::{
    change_password, get_operator_merchant as get_operator_merchant_service, list_all, login,
    me_merchant, set_operator_merchant_status, set_password, update_nickname,
};
use crate::service::role::AuditContext;
use crate::service::shop;

use super::{
    ChangeMerchantPasswordRequest, ChangeMerchantPasswordResponse, DeleteAvatarRequest,
    DeleteAvatarResponse, FreezeMerchantRequest, GetMerchantRequest, GetMerchantResponse,
    GetOperatorMerchantRequest, GetOperatorMerchantResponse, IdentityState, ListMerchantsRequest,
    ListMerchantsResponse, LoginMerchantRequest, LoginMerchantResponse,
    MerchantListItem as ProtoMerchantListItem, MerchantStatus as ProtoMerchantStatus,
    OperatorMerchantDetail, SetMerchantPasswordRequest, SetMerchantPasswordResponse,
    SetMerchantStatusResponse, UnfreezeMerchantRequest, UpdateMerchantProfileRequest,
    UpdateMerchantProfileResponse, UploadAvatarRequest, UploadAvatarResponse, ok_status,
    to_business_status, to_transport_status,
};

pub async fn login_merchant(
    grpc: &IdentityState,
    request: Request<LoginMerchantRequest>,
) -> Result<Response<LoginMerchantResponse>, Status> {
    let client_ip = super::client_ip(request.metadata());
    let user_agent = super::user_agent(request.metadata());
    let input = request.into_inner();

    let result = login(
        &grpc.db,
        &grpc.sessions,
        &grpc.login_attempts,
        client_ip,
        user_agent.as_deref(),
        LoginInput {
            username: input.username,
            password: input.password,
        },
    )
    .await;

    match result {
        Ok(token) => Ok(Response::new(LoginMerchantResponse {
            status: Some(ok_status()),
            token,
        })),
        Err(err) => match to_business_status(&err) {
            Some(status) => Ok(Response::new(LoginMerchantResponse {
                status: Some(status),
                ..Default::default()
            })),
            None => Err(to_transport_status(err)),
        },
    }
}

pub async fn set_merchant_password(
    grpc: &IdentityState,
    request: Request<SetMerchantPasswordRequest>,
) -> Result<Response<SetMerchantPasswordResponse>, Status> {
    let input = request.into_inner();

    let result = set_password(&grpc.db, &grpc.setup_tokens, &input.token, &input.password).await;

    match result {
        Ok(()) => Ok(Response::new(SetMerchantPasswordResponse {
            status: Some(ok_status()),
        })),
        Err(err) => match to_business_status(&err) {
            Some(status) => Ok(Response::new(SetMerchantPasswordResponse {
                status: Some(status),
            })),
            None => Err(to_transport_status(err)),
        },
    }
}

pub async fn get_operator_merchant(
    grpc: &IdentityState,
    request: Request<GetOperatorMerchantRequest>,
) -> Result<Response<GetOperatorMerchantResponse>, Status> {
    let input = request.into_inner();
    let merchant_id = Uuid::parse_str(&input.merchant_id)
        .map_err(|_| Status::invalid_argument("商户编号格式不正确（merchant_id）"))?;

    match get_operator_merchant_service(&grpc.db, merchant_id).await {
        Ok(detail) => Ok(Response::new(GetOperatorMerchantResponse {
            status: Some(ok_status()),
            merchant: Some(OperatorMerchantDetail {
                id: detail.merchant.id.to_string(),
                username: detail.merchant.username,
                email: detail.merchant.email,
                nickname: detail.merchant.nickname.unwrap_or_default(),
                avatar_url: avatar::avatar_url(
                    grpc.media.as_ref(),
                    detail.merchant.avatar_key.as_deref(),
                ),
                role_id: detail.role.id.to_string(),
                role_code: detail.role.code,
                role_name: detail.role.name,
                status: crate::service::merchant::merchant_status_label(&detail.merchant.status)
                    .to_owned(),
                shop_id: detail.shop.id.to_string(),
                shop_name: detail.shop.name,
                shop_logo_url: shop::logo_url(grpc.media.as_ref(), detail.shop.logo_key.as_deref()),
                shop_description: detail.shop.description.unwrap_or_default(),
                must_change_password: detail.merchant.must_change_password,
                created_at: detail.merchant.created_at.to_rfc3339(),
                updated_at: detail.merchant.updated_at.to_rfc3339(),
            }),
        })),
        Err(err) => match to_business_status(&err) {
            Some(status) => Ok(Response::new(GetOperatorMerchantResponse {
                status: Some(status),
                ..Default::default()
            })),
            None => Err(to_transport_status(err)),
        },
    }
}

pub async fn freeze_merchant(
    grpc: &IdentityState,
    request: Request<FreezeMerchantRequest>,
) -> Result<Response<SetMerchantStatusResponse>, Status> {
    handle_merchant_status(grpc, request, DomainMerchantStatus::Frozen).await
}

pub async fn unfreeze_merchant(
    grpc: &IdentityState,
    request: Request<UnfreezeMerchantRequest>,
) -> Result<Response<SetMerchantStatusResponse>, Status> {
    let ip = super::client_ip(request.metadata());
    let user_agent = super::user_agent(request.metadata());
    let input = request.into_inner();
    apply_merchant_status(
        grpc,
        &input.merchant_id,
        &input.actor_id,
        ip,
        user_agent,
        DomainMerchantStatus::Active,
    )
    .await
}

async fn handle_merchant_status(
    grpc: &IdentityState,
    request: Request<FreezeMerchantRequest>,
    status: DomainMerchantStatus,
) -> Result<Response<SetMerchantStatusResponse>, Status> {
    let ip = super::client_ip(request.metadata());
    let user_agent = super::user_agent(request.metadata());
    let input = request.into_inner();

    apply_merchant_status(
        grpc,
        &input.merchant_id,
        &input.actor_id,
        ip,
        user_agent,
        status,
    )
    .await
}

async fn apply_merchant_status(
    grpc: &IdentityState,
    merchant_id: &str,
    actor_id: &str,
    ip: Option<std::net::IpAddr>,
    user_agent: Option<String>,
    status: DomainMerchantStatus,
) -> Result<Response<SetMerchantStatusResponse>, Status> {
    let merchant_id = Uuid::parse_str(merchant_id)
        .map_err(|_| Status::invalid_argument("商户编号格式不正确（merchant_id）"))?;
    let audit_ctx = AuditContext {
        actor_id: Uuid::parse_str(actor_id)
            .map_err(|_| Status::invalid_argument("操作者编号格式不正确（actor_id）"))?,
        ip,
        user_agent,
    };

    match set_operator_merchant_status(&grpc.db, &grpc.sessions, merchant_id, status, &audit_ctx)
        .await
    {
        Ok(merchant) => Ok(Response::new(SetMerchantStatusResponse {
            status: Some(ok_status()),
            merchant_id: merchant.id.to_string(),
            merchant_status: crate::service::merchant::merchant_status_label(&merchant.status)
                .to_owned(),
        })),
        Err(err) => match to_business_status(&err) {
            Some(status) => Ok(Response::new(SetMerchantStatusResponse {
                status: Some(status),
                ..Default::default()
            })),
            None => Err(to_transport_status(err)),
        },
    }
}

pub async fn get_merchant(
    grpc: &IdentityState,
    request: Request<GetMerchantRequest>,
) -> Result<Response<GetMerchantResponse>, Status> {
    let input = request.into_inner();

    let id = Uuid::parse_str(&input.user_id)
        .map_err(|_| Status::invalid_argument("用户编号格式不正确（user_id）"))?;

    let result = me_merchant(&grpc.db, id).await;

    match result {
        Ok(profile) => Ok(Response::new(GetMerchantResponse {
            status: Some(ok_status()),
            id: profile.id.to_string(),
            username: profile.username,
            email: profile.email,
            shop_id: profile.shop_id.to_string(),
            shop_name: profile.shop_name,
            permissions: profile.permissions,
            nickname: profile.nickname.unwrap_or_default(),
            avatar_url: avatar::avatar_url(grpc.media.as_ref(), profile.avatar_key.as_deref()),
            must_change_password: profile.must_change_password,
        })),
        Err(err) => match to_business_status(&err) {
            Some(status) => Ok(Response::new(GetMerchantResponse {
                status: Some(status),
                ..Default::default()
            })),
            None => Err(to_transport_status(err)),
        },
    }
}

pub async fn upload_merchant_avatar(
    grpc: &IdentityState,
    request: Request<UploadAvatarRequest>,
) -> Result<Response<UploadAvatarResponse>, Status> {
    let input = request.into_inner();

    let id = Uuid::parse_str(&input.user_id)
        .map_err(|_| Status::invalid_argument("用户编号格式不正确（user_id）"))?;

    let result =
        avatar::upload_merchant_avatar(&grpc.db, grpc.media.as_ref(), id, input.image).await;

    match result {
        Ok(key) => Ok(Response::new(UploadAvatarResponse {
            status: Some(ok_status()),
            avatar_url: grpc.media.public_url(&key),
        })),
        Err(err) => match to_business_status(&err) {
            Some(status) => Ok(Response::new(UploadAvatarResponse {
                status: Some(status),
                ..Default::default()
            })),
            None => Err(to_transport_status(err)),
        },
    }
}

pub async fn delete_merchant_avatar(
    grpc: &IdentityState,
    request: Request<DeleteAvatarRequest>,
) -> Result<Response<DeleteAvatarResponse>, Status> {
    let input = request.into_inner();

    let id = Uuid::parse_str(&input.user_id)
        .map_err(|_| Status::invalid_argument("用户编号格式不正确（user_id）"))?;

    let result = avatar::delete_merchant_avatar(&grpc.db, grpc.media.as_ref(), id).await;

    match result {
        Ok(()) => Ok(Response::new(DeleteAvatarResponse {
            status: Some(ok_status()),
        })),
        Err(err) => match to_business_status(&err) {
            Some(status) => Ok(Response::new(DeleteAvatarResponse {
                status: Some(status),
            })),
            None => Err(to_transport_status(err)),
        },
    }
}

pub async fn list_merchants(
    grpc: &IdentityState,
    request: Request<ListMerchantsRequest>,
) -> Result<Response<ListMerchantsResponse>, Status> {
    let input = request.into_inner();
    let status = parse_merchant_status_filter(input.status)?;

    let result = list_all(
        &grpc.db,
        status,
        Some(input.keyword),
        Some(input.role),
        input.page,
        input.page_size,
    )
    .await;

    match result {
        Ok(page) => Ok(Response::new(ListMerchantsResponse {
            status: Some(ok_status()),
            merchants: page.items.into_iter().map(to_proto_merchant).collect(),
            total: page.total,
            page: page.page,
            page_size: page.page_size,
        })),
        Err(err) => match to_business_status(&err) {
            Some(status) => Ok(Response::new(ListMerchantsResponse {
                status: Some(status),
                ..Default::default()
            })),
            None => Err(to_transport_status(err)),
        },
    }
}

fn parse_merchant_status_filter(value: i32) -> Result<Option<DomainMerchantStatus>, Status> {
    match ProtoMerchantStatus::try_from(value) {
        Ok(ProtoMerchantStatus::Unspecified) => Ok(None),
        Ok(ProtoMerchantStatus::Active) => Ok(Some(DomainMerchantStatus::Active)),
        Ok(ProtoMerchantStatus::Frozen) => Ok(Some(DomainMerchantStatus::Frozen)),
        Err(_) => Err(Status::invalid_argument("商户状态不正确")),
    }
}

fn to_proto_merchant(item: crate::service::merchant::MerchantListItem) -> ProtoMerchantListItem {
    ProtoMerchantListItem {
        id: item.merchant.id.to_string(),
        username: item.merchant.username,
        email: item.merchant.email,
        shop_id: item.merchant.shop_id.to_string(),
        shop_name: item.shop_name,
        role: item.role,
        status: merchant_status_label(item.merchant.status).to_owned(),
        created_at: item.merchant.created_at.to_rfc3339(),
    }
}

fn merchant_status_label(status: DomainMerchantStatus) -> &'static str {
    match status {
        DomainMerchantStatus::Active => "active",
        DomainMerchantStatus::Frozen => "frozen",
    }
}

pub async fn update_merchant_profile(
    grpc: &IdentityState,
    request: Request<UpdateMerchantProfileRequest>,
) -> Result<Response<UpdateMerchantProfileResponse>, Status> {
    let input = request.into_inner();

    let id = Uuid::parse_str(&input.user_id)
        .map_err(|_| Status::invalid_argument("用户编号格式不正确（user_id）"))?;

    let result = update_nickname(&grpc.db, id, &input.nickname).await;

    match result {
        Ok(nickname) => Ok(Response::new(UpdateMerchantProfileResponse {
            status: Some(ok_status()),
            nickname: nickname.unwrap_or_default(),
        })),
        Err(err) => match to_business_status(&err) {
            Some(status) => Ok(Response::new(UpdateMerchantProfileResponse {
                status: Some(status),
                ..Default::default()
            })),
            None => Err(to_transport_status(err)),
        },
    }
}

pub async fn change_merchant_password(
    grpc: &IdentityState,
    request: Request<ChangeMerchantPasswordRequest>,
) -> Result<Response<ChangeMerchantPasswordResponse>, Status> {
    let client_ip = super::client_ip(request.metadata());
    let input = request.into_inner();

    let id = Uuid::parse_str(&input.user_id)
        .map_err(|_| Status::invalid_argument("用户编号格式不正确（user_id）"))?;

    let result = change_password(
        &grpc.db,
        &grpc.sessions,
        &grpc.login_attempts,
        id,
        client_ip,
        &input.old_password,
        &input.new_password,
    )
    .await;

    match result {
        Ok(()) => Ok(Response::new(ChangeMerchantPasswordResponse {
            status: Some(ok_status()),
        })),
        Err(err) => match to_business_status(&err) {
            Some(status) => Ok(Response::new(ChangeMerchantPasswordResponse {
                status: Some(status),
            })),
            None => Err(to_transport_status(err)),
        },
    }
}
