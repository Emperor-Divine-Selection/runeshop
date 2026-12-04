use axum::extract::{Path, State};
use common::response::Meta;
use serde::{Deserialize, Serialize};

use crate::{
    grpc::{ListUnactivatedMerchantsRequest, ResendMerchantInviteRequest},
    state::GatewayState,
    transport::error::ApiError,
    transport::extract::ApiQuery,
    transport::response::Envelope,
};

use super::DEFAULT_PAGE_SIZE;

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
