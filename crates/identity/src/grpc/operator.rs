use tonic::{Request, Response, Status};
use uuid::Uuid;

use crate::service::LoginInput;
use crate::service::avatar;
use crate::service::operator::{change_password, login, me_operator, update_nickname};

use super::{
    ChangeOperatorPasswordRequest, ChangeOperatorPasswordResponse, DeleteAvatarRequest,
    DeleteAvatarResponse, GetOperatorRequest, GetOperatorResponse, IdentityState,
    LoginOperatorRequest, LoginOperatorResponse, UpdateOperatorProfileRequest,
    UpdateOperatorProfileResponse, UploadAvatarRequest, UploadAvatarResponse, ok_status,
    to_business_status, to_transport_status,
};

pub async fn login_operator(
    grpc: &IdentityState,
    request: Request<LoginOperatorRequest>,
) -> Result<Response<LoginOperatorResponse>, Status> {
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
        Ok(token) => Ok(Response::new(LoginOperatorResponse {
            status: Some(ok_status()),
            token,
        })),
        Err(err) => match to_business_status(&err) {
            Some(status) => Ok(Response::new(LoginOperatorResponse {
                status: Some(status),
                ..Default::default()
            })),
            None => Err(to_transport_status(err)),
        },
    }
}

pub async fn get_operator(
    grpc: &IdentityState,
    request: Request<GetOperatorRequest>,
) -> Result<Response<GetOperatorResponse>, Status> {
    let input = request.into_inner();

    let id = Uuid::parse_str(&input.user_id)
        .map_err(|_| Status::invalid_argument("用户编号格式不正确（user_id）"))?;

    let result = me_operator(&grpc.db, id).await;

    match result {
        Ok(profile) => Ok(Response::new(GetOperatorResponse {
            status: Some(ok_status()),
            id: profile.id.to_string(),
            username: profile.username,
            email: profile.email,
            permissions: profile.permissions,
            nickname: profile.nickname.unwrap_or_default(),
            avatar_url: avatar::avatar_url(grpc.media.as_ref(), profile.avatar_key.as_deref()),
            must_change_password: profile.must_change_password,
        })),
        Err(err) => match to_business_status(&err) {
            Some(status) => Ok(Response::new(GetOperatorResponse {
                status: Some(status),
                ..Default::default()
            })),
            None => Err(to_transport_status(err)),
        },
    }
}

pub async fn upload_operator_avatar(
    grpc: &IdentityState,
    request: Request<UploadAvatarRequest>,
) -> Result<Response<UploadAvatarResponse>, Status> {
    let input = request.into_inner();

    let id = Uuid::parse_str(&input.user_id)
        .map_err(|_| Status::invalid_argument("用户编号格式不正确（user_id）"))?;

    let result =
        avatar::upload_operator_avatar(&grpc.db, grpc.media.as_ref(), id, input.image).await;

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

pub async fn delete_operator_avatar(
    grpc: &IdentityState,
    request: Request<DeleteAvatarRequest>,
) -> Result<Response<DeleteAvatarResponse>, Status> {
    let input = request.into_inner();

    let id = Uuid::parse_str(&input.user_id)
        .map_err(|_| Status::invalid_argument("用户编号格式不正确（user_id）"))?;

    let result = avatar::delete_operator_avatar(&grpc.db, grpc.media.as_ref(), id).await;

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

pub async fn update_operator_profile(
    grpc: &IdentityState,
    request: Request<UpdateOperatorProfileRequest>,
) -> Result<Response<UpdateOperatorProfileResponse>, Status> {
    let input = request.into_inner();

    let id = Uuid::parse_str(&input.user_id)
        .map_err(|_| Status::invalid_argument("用户编号格式不正确（user_id）"))?;

    let result = update_nickname(&grpc.db, id, &input.nickname).await;

    match result {
        Ok(nickname) => Ok(Response::new(UpdateOperatorProfileResponse {
            status: Some(ok_status()),
            nickname: nickname.unwrap_or_default(),
        })),
        Err(err) => match to_business_status(&err) {
            Some(status) => Ok(Response::new(UpdateOperatorProfileResponse {
                status: Some(status),
                ..Default::default()
            })),
            None => Err(to_transport_status(err)),
        },
    }
}

pub async fn change_operator_password(
    grpc: &IdentityState,
    request: Request<ChangeOperatorPasswordRequest>,
) -> Result<Response<ChangeOperatorPasswordResponse>, Status> {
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
        Ok(()) => Ok(Response::new(ChangeOperatorPasswordResponse {
            status: Some(ok_status()),
        })),
        Err(err) => match to_business_status(&err) {
            Some(status) => Ok(Response::new(ChangeOperatorPasswordResponse {
                status: Some(status),
            })),
            None => Err(to_transport_status(err)),
        },
    }
}
