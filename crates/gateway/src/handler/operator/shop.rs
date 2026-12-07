use axum::{
    Extension,
    extract::{Path, State},
    http::{HeaderMap, header::USER_AGENT},
};
use common::response::Meta;
use serde::{Deserialize, Serialize};

use crate::{
    grpc::{
        FreezeShopRequest, GetShopRequest, ListShopsRequest, ShopStatus as ProtoShopStatus,
        UnfreezeShopRequest, attach_actor_id, attach_client_ip, attach_user_agent,
    },
    middleware::CurrentUser,
    state::GatewayState,
    transport::client_ip::ClientIp,
    transport::error::ApiError,
    transport::extract::ApiQuery,
    transport::response::Envelope,
};

use super::{DEFAULT_PAGE_SIZE, invalid_params};

#[derive(Deserialize)]
pub struct ShopListQuery {
    /// `active` / `frozen`；缺省或空串 = 全部
    pub status: Option<String>,
    /// 店名 / 简介
    pub keyword: Option<String>,
    pub page: Option<u32>,
    pub page_size: Option<u32>,
}

#[derive(Serialize)]
pub struct ShopReply {
    pub id: String,
    pub name: String,
    pub status: String,
    pub created_at: String,
    pub logo_url: String,
    pub description: String,
}

/// 运营看全部店铺；分页进 `meta`（§5）。
pub async fn list_shops(
    State(state): State<GatewayState>,
    ApiQuery(query): ApiQuery<ShopListQuery>,
) -> Result<Envelope<Vec<ShopReply>>, ApiError> {
    let status = match parse_status(query.status.as_deref()) {
        Ok(status) => status,
        Err(message) => return Ok(Envelope::business(invalid_params(message))),
    };

    let mut client = state.identity.clone();

    let reply = client
        .list_shops(ListShopsRequest {
            status,
            keyword: query.keyword.unwrap_or_default(),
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
            .shops
            .into_iter()
            .map(|shop| ShopReply {
                id: shop.id,
                name: shop.name,
                status: shop.status,
                created_at: shop.created_at,
                logo_url: shop.logo_url,
                description: shop.description,
            })
            .collect(),
        meta,
    ))
}

fn parse_status(raw: Option<&str>) -> Result<i32, String> {
    match raw {
        None | Some("") => Ok(ProtoShopStatus::Unspecified as i32),
        Some("active") => Ok(ProtoShopStatus::Active as i32),
        Some("frozen") => Ok(ProtoShopStatus::Frozen as i32),
        Some(other) => Err(format!("店铺状态不正确：{other}。只能是 active 或 frozen")),
    }
}

#[derive(Serialize)]
pub struct ShopDetailReply {
    pub id: String,
    pub name: String,
    pub status: String,
    pub created_at: String,
    pub owner_username: String,
    pub owner_email: String,
    pub merchant_count: u64,
    pub logo_url: String,
    pub description: String,
}

/// 店铺详情：店主账号 + 商户数量。
pub async fn get_shop(
    State(state): State<GatewayState>,
    Path(shop_id): Path<String>,
) -> Result<Envelope<ShopDetailReply>, ApiError> {
    let mut client = state.identity.clone();

    let reply = client
        .get_shop(GetShopRequest { shop_id })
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

    let Some(shop) = reply.shop else {
        return Err(ApiError::internal(
            "身份服务（identity）返回的数据缺少店铺（shop）",
        ));
    };

    Ok(Envelope::ok(ShopDetailReply {
        id: shop.id,
        name: shop.name,
        status: shop.status,
        created_at: shop.created_at,
        owner_username: shop.owner_username,
        owner_email: shop.owner_email,
        merchant_count: shop.merchant_count,
        logo_url: shop.logo_url,
        description: shop.description,
    }))
}

#[derive(Serialize)]
pub struct ShopStatusReply {
    pub status: String,
}

pub async fn freeze_shop(
    State(state): State<GatewayState>,
    Extension(current): Extension<CurrentUser>,
    ClientIp(ip): ClientIp,
    headers: HeaderMap,
    Path(shop_id): Path<String>,
) -> Result<Envelope<ShopStatusReply>, ApiError> {
    let user_agent = headers
        .get(USER_AGENT)
        .and_then(|value| value.to_str().ok());

    let mut request = tonic::Request::new(FreezeShopRequest { shop_id });
    attach_actor_id(&mut request, &current.id);
    attach_client_ip(&mut request, ip);
    attach_user_agent(&mut request, user_agent);

    let reply = state
        .identity
        .clone()
        .freeze_shop(request)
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

    Ok(Envelope::ok(ShopStatusReply {
        status: reply.shop_status,
    }))
}

pub async fn unfreeze_shop(
    State(state): State<GatewayState>,
    Extension(current): Extension<CurrentUser>,
    ClientIp(ip): ClientIp,
    headers: HeaderMap,
    Path(shop_id): Path<String>,
) -> Result<Envelope<ShopStatusReply>, ApiError> {
    let user_agent = headers
        .get(USER_AGENT)
        .and_then(|value| value.to_str().ok());

    let mut request = tonic::Request::new(UnfreezeShopRequest { shop_id });
    attach_actor_id(&mut request, &current.id);
    attach_client_ip(&mut request, ip);
    attach_user_agent(&mut request, user_agent);

    let reply = state
        .identity
        .clone()
        .unfreeze_shop(request)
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

    Ok(Envelope::ok(ShopStatusReply {
        status: reply.shop_status,
    }))
}
