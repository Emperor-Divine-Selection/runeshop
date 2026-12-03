use tonic::{Request, Response, Status};
use uuid::Uuid;

use crate::service::LoginInput;
use crate::service::avatar;
use crate::service::merchant::{
    change_password, login, me_merchant, set_password, update_nickname,
};

use super::{
    ChangeMerchantPasswordRequest, ChangeMerchantPasswordResponse, DeleteAvatarRequest,
    DeleteAvatarResponse, GetMerchantRequest, GetMerchantResponse, IdentityState,
    LoginMerchantRequest, LoginMerchantResponse, SetMerchantPasswordRequest,
    SetMerchantPasswordResponse, UpdateMerchantProfileRequest, UpdateMerchantProfileResponse,
    UploadAvatarRequest, UploadAvatarResponse, ok_status, to_business_status, to_transport_status,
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
