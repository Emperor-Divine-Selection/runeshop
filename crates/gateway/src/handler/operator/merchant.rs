use axum::extract::{Path, State};
use common::response::Meta;
use serde::{Deserialize, Serialize};

use crate::{
    grpc::{
        GetOperatorMerchantRequest, ListMerchantsRequest, ListUnactivatedMerchantsRequest,
        MerchantStatus as ProtoMerchantStatus, ResendMerchantInviteRequest,
    },
    state::GatewayState,
    transport::error::ApiError,
    transport::extract::ApiQuery,
    transport::response::Envelope,
};

use super::{DEFAULT_PAGE_SIZE, invalid_params};

#[derive(Deserialize)]
pub struct MerchantListQuery {
    pub page: Option<u32>,
    pub page_size: Option<u32>,
}

#[derive(Deserialize)]
pub struct AllMerchantListQuery {
    /// `active` / `frozen`；缺省或空串 = 全部
    pub status: Option<String>,
    pub page: Option<u32>,
    pub page_size: Option<u32>,
}

#[derive(Serialize)]
pub struct MerchantListReply {
    pub id: String,
    pub username: String,
    pub email: String,
    pub shop_id: String,
    pub shop_name: String,
    pub role: String,
    pub status: String,
    pub created_at: String,
}

/// 运营看全部商户账号。
pub async fn list_merchants(
    State(state): State<GatewayState>,
    ApiQuery(query): ApiQuery<AllMerchantListQuery>,
) -> Result<Envelope<Vec<MerchantListReply>>, ApiError> {
    let status = match parse_status(query.status.as_deref()) {
        Ok(status) => status,
        Err(message) => return Ok(Envelope::business(invalid_params(message))),
    };

    let mut client = state.identity.clone();

    let reply = client
        .list_merchants(ListMerchantsRequest {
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
        reply
            .merchants
            .into_iter()
            .map(|merchant| MerchantListReply {
                id: merchant.id,
                username: merchant.username,
                email: merchant.email,
                shop_id: merchant.shop_id,
                shop_name: merchant.shop_name,
                role: merchant.role,
                status: merchant.status,
                created_at: merchant.created_at,
            })
            .collect(),
        meta,
    ))
}

fn parse_status(raw: Option<&str>) -> Result<i32, String> {
    match raw {
        None | Some("") => Ok(ProtoMerchantStatus::Unspecified as i32),
        Some("active") => Ok(ProtoMerchantStatus::Active as i32),
        Some("frozen") => Ok(ProtoMerchantStatus::Frozen as i32),
        Some(other) => Err(format!("商户状态不正确：{other}。只能是 active 或 frozen")),
    }
}

#[derive(Serialize)]
pub struct MerchantDetailReply {
    pub id: String,
    pub username: String,
    pub email: String,
    pub nickname: String,
    pub avatar_url: String,
    pub role_id: String,
    pub role_code: String,
    pub role_name: String,
    pub status: String,
    pub shop_id: String,
    pub shop_name: String,
    pub shop_logo_url: String,
    pub shop_description: String,
    pub must_change_password: bool,
    pub created_at: String,
    pub updated_at: String,
}

pub async fn get_merchant(
    State(state): State<GatewayState>,
    Path(merchant_id): Path<String>,
) -> Result<Envelope<MerchantDetailReply>, ApiError> {
    let reply = state
        .identity
        .clone()
        .get_operator_merchant(tonic::Request::new(GetOperatorMerchantRequest {
            merchant_id,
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

    let Some(merchant) = reply.merchant else {
        return Err(ApiError::internal(
            "身份服务（identity）返回的数据缺少商户（merchant）",
        ));
    };

    Ok(Envelope::ok(MerchantDetailReply {
        id: merchant.id,
        username: merchant.username,
        email: merchant.email,
        nickname: merchant.nickname,
        avatar_url: merchant.avatar_url,
        role_id: merchant.role_id,
        role_code: merchant.role_code,
        role_name: merchant.role_name,
        status: merchant.status,
        shop_id: merchant.shop_id,
        shop_name: merchant.shop_name,
        shop_logo_url: merchant.shop_logo_url,
        shop_description: merchant.shop_description,
        must_change_password: merchant.must_change_password,
        created_at: merchant.created_at,
        updated_at: merchant.updated_at,
    }))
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
