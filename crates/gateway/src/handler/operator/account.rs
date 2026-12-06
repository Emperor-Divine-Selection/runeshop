use axum::{
    Extension,
    extract::{Path, State},
    http::{HeaderMap, header::USER_AGENT},
};
use common::response::Meta;
use serde::{Deserialize, Serialize};

use crate::{
    grpc::{
        CreateOperatorAccountRequest, ListOperatorAccountsRequest, OperatorAccountItem,
        ResetOperatorAccountPasswordRequest, SetOperatorAccountStatusRequest,
        UpdateOperatorAccountRequest, attach_client_ip, attach_user_agent,
    },
    middleware::CurrentUser,
    state::GatewayState,
    transport::client_ip::ClientIp,
    transport::error::ApiError,
    transport::extract::{ApiJson, ApiQuery},
    transport::response::Envelope,
};

#[derive(Deserialize)]
pub struct ListAccountsQuery {
    #[serde(default = "default_page")]
    pub page: u32,
    #[serde(default = "default_page_size")]
    pub page_size: u32,
}

#[derive(Deserialize)]
pub struct CreateAccountBody {
    pub username: String,
    pub email: String,
    pub password: String,
    pub role_id: String,
}

#[derive(Deserialize)]
pub struct UpdateAccountBody {
    pub role_id: String,
}

#[derive(Deserialize)]
pub struct ResetAccountPasswordBody {
    pub password: String,
}

#[derive(Serialize)]
pub struct AccountReply {
    pub id: String,
    pub username: String,
    pub email: String,
    pub role_id: String,
    pub role_code: String,
    pub role_name: String,
    pub status: String,
    pub must_change_password: bool,
    pub avatar_url: String,
    pub created_at: String,
    pub updated_at: String,
}

fn default_page() -> u32 {
    1
}

fn default_page_size() -> u32 {
    20
}

pub async fn list_accounts(
    State(state): State<GatewayState>,
    ApiQuery(query): ApiQuery<ListAccountsQuery>,
) -> Result<Envelope<Vec<AccountReply>>, ApiError> {
    let reply = state
        .identity
        .clone()
        .list_operator_accounts(tonic::Request::new(ListOperatorAccountsRequest {
            page: query.page,
            page_size: query.page_size,
        }))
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
        reply.accounts.into_iter().map(to_account_reply).collect(),
        meta,
    ))
}

pub async fn create_account(
    State(state): State<GatewayState>,
    Extension(current): Extension<CurrentUser>,
    ClientIp(ip): ClientIp,
    headers: HeaderMap,
    ApiJson(body): ApiJson<CreateAccountBody>,
) -> Result<Envelope<AccountReply>, ApiError> {
    let user_agent = headers
        .get(USER_AGENT)
        .and_then(|value| value.to_str().ok());

    let mut request = tonic::Request::new(CreateOperatorAccountRequest {
        actor_id: current.id,
        username: body.username,
        email: body.email,
        password: body.password,
        role_id: body.role_id,
    });
    attach_client_ip(&mut request, ip);
    attach_user_agent(&mut request, user_agent);

    let reply = state
        .identity
        .clone()
        .create_operator_account(request)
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

    let Some(account) = reply.account else {
        return Err(ApiError::internal(
            "身份服务（identity）返回的数据缺少运营账号（account）",
        ));
    };

    Ok(Envelope::ok(to_account_reply(account)))
}

pub async fn update_account(
    State(state): State<GatewayState>,
    Extension(current): Extension<CurrentUser>,
    ClientIp(ip): ClientIp,
    headers: HeaderMap,
    Path(operator_id): Path<String>,
    ApiJson(body): ApiJson<UpdateAccountBody>,
) -> Result<Envelope<AccountReply>, ApiError> {
    let user_agent = headers
        .get(USER_AGENT)
        .and_then(|value| value.to_str().ok());

    let mut request = tonic::Request::new(UpdateOperatorAccountRequest {
        actor_id: current.id,
        operator_id,
        role_id: body.role_id,
    });
    attach_client_ip(&mut request, ip);
    attach_user_agent(&mut request, user_agent);

    let reply = state
        .identity
        .clone()
        .update_operator_account(request)
        .await?
        .into_inner();

    account_response(reply.status, reply.account)
}

pub async fn disable_account(
    State(state): State<GatewayState>,
    Extension(current): Extension<CurrentUser>,
    ClientIp(ip): ClientIp,
    headers: HeaderMap,
    Path(operator_id): Path<String>,
) -> Result<Envelope<AccountReply>, ApiError> {
    set_account_status(state, current, ip, headers, operator_id, false).await
}

pub async fn enable_account(
    State(state): State<GatewayState>,
    Extension(current): Extension<CurrentUser>,
    ClientIp(ip): ClientIp,
    headers: HeaderMap,
    Path(operator_id): Path<String>,
) -> Result<Envelope<AccountReply>, ApiError> {
    set_account_status(state, current, ip, headers, operator_id, true).await
}

async fn set_account_status(
    state: GatewayState,
    current: CurrentUser,
    ip: Option<std::net::IpAddr>,
    headers: HeaderMap,
    operator_id: String,
    enabled: bool,
) -> Result<Envelope<AccountReply>, ApiError> {
    let user_agent = headers
        .get(USER_AGENT)
        .and_then(|value| value.to_str().ok());

    let mut request = tonic::Request::new(SetOperatorAccountStatusRequest {
        actor_id: current.id,
        operator_id,
    });
    attach_client_ip(&mut request, ip);
    attach_user_agent(&mut request, user_agent);

    let reply = if enabled {
        state
            .identity
            .clone()
            .enable_operator_account(request)
            .await?
            .into_inner()
    } else {
        state
            .identity
            .clone()
            .disable_operator_account(request)
            .await?
            .into_inner()
    };

    account_response(reply.status, reply.account)
}

pub async fn reset_password(
    State(state): State<GatewayState>,
    Extension(current): Extension<CurrentUser>,
    ClientIp(ip): ClientIp,
    headers: HeaderMap,
    Path(operator_id): Path<String>,
    ApiJson(body): ApiJson<ResetAccountPasswordBody>,
) -> Result<Envelope<()>, ApiError> {
    let user_agent = headers
        .get(USER_AGENT)
        .and_then(|value| value.to_str().ok());

    let mut request = tonic::Request::new(ResetOperatorAccountPasswordRequest {
        actor_id: current.id,
        operator_id,
        password: body.password,
    });
    attach_client_ip(&mut request, ip);
    attach_user_agent(&mut request, user_agent);

    let reply = state
        .identity
        .clone()
        .reset_operator_account_password(request)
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

fn account_response(
    status: Option<crate::grpc::BusinessStatus>,
    account: Option<OperatorAccountItem>,
) -> Result<Envelope<AccountReply>, ApiError> {
    let Some(status) = status else {
        return Err(ApiError::internal(
            "身份服务（identity）返回的数据缺少状态字段（status）",
        ));
    };
    if status.code != 0 {
        return Ok(Envelope::business(status));
    }

    let Some(account) = account else {
        return Err(ApiError::internal(
            "身份服务（identity）返回的数据缺少运营账号（account）",
        ));
    };

    Ok(Envelope::ok(to_account_reply(account)))
}

fn to_account_reply(account: OperatorAccountItem) -> AccountReply {
    AccountReply {
        id: account.id,
        username: account.username,
        email: account.email,
        role_id: account.role_id,
        role_code: account.role_code,
        role_name: account.role_name,
        status: account.status,
        must_change_password: account.must_change_password,
        avatar_url: account.avatar_url,
        created_at: account.created_at,
        updated_at: account.updated_at,
    }
}
