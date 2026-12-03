use tonic::{Request, Response, Status};
use uuid::Uuid;

use crate::service::LoginInput;
use crate::service::avatar;
use crate::service::customer::{
    RegisterInput, change_password, login, me, register, update_nickname,
};

use super::{
    ChangeCustomerPasswordRequest, ChangeCustomerPasswordResponse, DeleteAvatarRequest,
    DeleteAvatarResponse, GetCustomerRequest, GetCustomerResponse, IdentityState,
    LoginCustomerRequest, LoginCustomerResponse, RegisterCustomerRequest, RegisterCustomerResponse,
    UpdateCustomerProfileRequest, UpdateCustomerProfileResponse, UploadAvatarRequest,
    UploadAvatarResponse, ok_status, to_business_status, to_transport_status,
};

pub async fn register_customer(
    grpc: &IdentityState,
    request: Request<RegisterCustomerRequest>,
) -> Result<Response<RegisterCustomerResponse>, Status> {
    let input = request.into_inner();

    let result = register(
        &grpc.db,
        RegisterInput {
            username: input.username,
            email: input.email,
            password: input.password,
        },
    )
    .await;

    match result {
        Ok(model) => Ok(Response::new(RegisterCustomerResponse {
            status: Some(ok_status()),
            id: model.id.to_string(),
            username: model.username,
            email: model.email,
        })),
        Err(err) => match to_business_status(&err) {
            Some(status) => Ok(Response::new(RegisterCustomerResponse {
                status: Some(status),
                ..Default::default()
            })),
            None => Err(to_transport_status(err)),
        },
    }
}

pub async fn login_customer(
    grpc: &IdentityState,
    request: Request<LoginCustomerRequest>,
) -> Result<Response<LoginCustomerResponse>, Status> {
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
        Ok(token) => Ok(Response::new(LoginCustomerResponse {
            status: Some(ok_status()),
            token,
        })),
        Err(err) => match to_business_status(&err) {
            Some(status) => Ok(Response::new(LoginCustomerResponse {
                status: Some(status),
                ..Default::default()
            })),
            None => Err(to_transport_status(err)),
        },
    }
}

pub async fn get_customer(
    grpc: &IdentityState,
    request: Request<GetCustomerRequest>,
) -> Result<Response<GetCustomerResponse>, Status> {
    let input = request.into_inner();

    // user_id 来自 gateway（它已经调过 ValidateSession），不是 token
    let id = Uuid::parse_str(&input.user_id)
        .map_err(|_| Status::invalid_argument("用户编号格式不正确（user_id）"))?;

    match me(&grpc.db, id).await {
        Ok(model) => Ok(Response::new(GetCustomerResponse {
            status: Some(ok_status()),
            id: model.id.to_string(),
            username: model.username,
            email: model.email,
            nickname: model.nickname.unwrap_or_default(),
            avatar_url: avatar::avatar_url(grpc.media.as_ref(), model.avatar_key.as_deref()),
        })),
        Err(err) => match to_business_status(&err) {
            Some(status) => Ok(Response::new(GetCustomerResponse {
                status: Some(status),
                ..Default::default()
            })),
            None => Err(to_transport_status(err)),
        },
    }
}

pub async fn upload_customer_avatar(
    grpc: &IdentityState,
    request: Request<UploadAvatarRequest>,
) -> Result<Response<UploadAvatarResponse>, Status> {
    let input = request.into_inner();

    let id = Uuid::parse_str(&input.user_id)
        .map_err(|_| Status::invalid_argument("用户编号格式不正确（user_id）"))?;

    let result =
        avatar::upload_customer_avatar(&grpc.db, grpc.media.as_ref(), id, input.image).await;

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

pub async fn delete_customer_avatar(
    grpc: &IdentityState,
    request: Request<DeleteAvatarRequest>,
) -> Result<Response<DeleteAvatarResponse>, Status> {
    let input = request.into_inner();

    let id = Uuid::parse_str(&input.user_id)
        .map_err(|_| Status::invalid_argument("用户编号格式不正确（user_id）"))?;

    let result = avatar::delete_customer_avatar(&grpc.db, grpc.media.as_ref(), id).await;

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

pub async fn update_customer_profile(
    grpc: &IdentityState,
    request: Request<UpdateCustomerProfileRequest>,
) -> Result<Response<UpdateCustomerProfileResponse>, Status> {
    let input = request.into_inner();

    let id = Uuid::parse_str(&input.user_id)
        .map_err(|_| Status::invalid_argument("用户编号格式不正确（user_id）"))?;

    let result = update_nickname(&grpc.db, id, &input.nickname).await;

    match result {
        Ok(nickname) => Ok(Response::new(UpdateCustomerProfileResponse {
            status: Some(ok_status()),
            nickname: nickname.unwrap_or_default(),
        })),
        Err(err) => match to_business_status(&err) {
            Some(status) => Ok(Response::new(UpdateCustomerProfileResponse {
                status: Some(status),
                ..Default::default()
            })),
            None => Err(to_transport_status(err)),
        },
    }
}

pub async fn change_customer_password(
    grpc: &IdentityState,
    request: Request<ChangeCustomerPasswordRequest>,
) -> Result<Response<ChangeCustomerPasswordResponse>, Status> {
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
        Ok(()) => Ok(Response::new(ChangeCustomerPasswordResponse {
            status: Some(ok_status()),
        })),
        Err(err) => match to_business_status(&err) {
            Some(status) => Ok(Response::new(ChangeCustomerPasswordResponse {
                status: Some(status),
            })),
            None => Err(to_transport_status(err)),
        },
    }
}
