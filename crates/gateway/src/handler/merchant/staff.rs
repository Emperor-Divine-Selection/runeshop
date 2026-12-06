use axum::{
    Extension,
    extract::State,
    http::{HeaderMap, header::USER_AGENT},
};
use common::response::Meta;
use serde::{Deserialize, Serialize};

use super::common::fetch_shop_id;
use crate::{
    grpc::{
        CreateMerchantStaffRequest, ListMerchantStaffRequest, MerchantStaffItem, attach_client_ip,
        attach_user_agent,
    },
    middleware::CurrentUser,
    state::GatewayState,
    transport::client_ip::ClientIp,
    transport::error::ApiError,
    transport::extract::{ApiJson, ApiQuery},
    transport::response::Envelope,
};

#[derive(Deserialize)]
pub struct ListStaffQuery {
    #[serde(default = "default_page")]
    pub page: u32,
    #[serde(default = "default_page_size")]
    pub page_size: u32,
}

#[derive(Deserialize)]
pub struct CreateStaffBody {
    pub username: String,
    pub email: String,
    pub password: String,
    pub role_id: String,
}

#[derive(Serialize)]
pub struct StaffReply {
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

pub async fn list_staff(
    State(state): State<GatewayState>,
    Extension(current): Extension<CurrentUser>,
    ApiQuery(query): ApiQuery<ListStaffQuery>,
) -> Result<Envelope<Vec<StaffReply>>, ApiError> {
    let shop_id = match fetch_shop_id(&state, &current).await? {
        Ok(shop_id) => shop_id,
        Err(status) => return Ok(Envelope::business(status)),
    };

    let reply = state
        .identity
        .clone()
        .list_merchant_staff(tonic::Request::new(ListMerchantStaffRequest {
            shop_id,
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
        reply.staff.into_iter().map(to_staff_reply).collect(),
        meta,
    ))
}

pub async fn create_staff(
    State(state): State<GatewayState>,
    Extension(current): Extension<CurrentUser>,
    ClientIp(ip): ClientIp,
    headers: HeaderMap,
    ApiJson(body): ApiJson<CreateStaffBody>,
) -> Result<Envelope<StaffReply>, ApiError> {
    let shop_id = match fetch_shop_id(&state, &current).await? {
        Ok(shop_id) => shop_id,
        Err(status) => return Ok(Envelope::business(status)),
    };
    let user_agent = headers
        .get(USER_AGENT)
        .and_then(|value| value.to_str().ok());

    let mut request = tonic::Request::new(CreateMerchantStaffRequest {
        shop_id,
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
        .create_merchant_staff(request)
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

    let Some(staff) = reply.staff else {
        return Err(ApiError::internal(
            "身份服务（identity）返回的数据缺少员工（staff）",
        ));
    };

    Ok(Envelope::ok(to_staff_reply(staff)))
}

fn to_staff_reply(staff: MerchantStaffItem) -> StaffReply {
    StaffReply {
        id: staff.id,
        username: staff.username,
        email: staff.email,
        role_id: staff.role_id,
        role_code: staff.role_code,
        role_name: staff.role_name,
        status: staff.status,
        must_change_password: staff.must_change_password,
        avatar_url: staff.avatar_url,
        created_at: staff.created_at,
        updated_at: staff.updated_at,
    }
}
