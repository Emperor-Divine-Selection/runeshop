use axum::{Extension, extract::State};
use serde::{Deserialize, Serialize};

use super::common::fetch_shop_id;
use crate::{
    grpc::{
        BusinessStatus, GetMerchantShopRequest, MerchantShopDetail, UpdateMerchantShopRequest,
        UploadShopLogoRequest,
    },
    middleware::CurrentUser,
    state::GatewayState,
    transport::error::ApiError,
    transport::extract::{ApiBytes, ApiJson},
    transport::response::Envelope,
};

#[derive(Serialize)]
pub struct ShopReply {
    pub id: String,
    pub name: String,
    pub description: String,
    pub logo_url: String,
    pub status: String,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Deserialize)]
pub struct UpdateShopBody {
    /// 缺省 = 不修改；空串 = 清空
    #[serde(default)]
    pub description: Option<String>,
}

#[derive(Serialize)]
pub struct ShopLogoReply {
    pub logo_url: String,
}

pub async fn get_shop(
    State(state): State<GatewayState>,
    Extension(current): Extension<CurrentUser>,
) -> Result<Envelope<ShopReply>, ApiError> {
    let shop_id = match fetch_shop_id(&state, &current).await? {
        Ok(shop_id) => shop_id,
        Err(status) => return Ok(Envelope::business(status)),
    };

    let reply = state
        .identity
        .clone()
        .get_merchant_shop(GetMerchantShopRequest { shop_id })
        .await?
        .into_inner();

    shop_response(reply.status, reply.shop)
}

pub async fn update_shop(
    State(state): State<GatewayState>,
    Extension(current): Extension<CurrentUser>,
    ApiJson(body): ApiJson<UpdateShopBody>,
) -> Result<Envelope<ShopReply>, ApiError> {
    let shop_id = match fetch_shop_id(&state, &current).await? {
        Ok(shop_id) => shop_id,
        Err(status) => return Ok(Envelope::business(status)),
    };

    let reply = state
        .identity
        .clone()
        .update_merchant_shop(UpdateMerchantShopRequest {
            shop_id,
            description: body.description,
        })
        .await?
        .into_inner();

    shop_response(reply.status, reply.shop)
}

pub async fn upload_logo(
    State(state): State<GatewayState>,
    Extension(current): Extension<CurrentUser>,
    ApiBytes(bytes): ApiBytes,
) -> Result<Envelope<ShopLogoReply>, ApiError> {
    let shop_id = match fetch_shop_id(&state, &current).await? {
        Ok(shop_id) => shop_id,
        Err(status) => return Ok(Envelope::business(status)),
    };

    let reply = state
        .identity
        .clone()
        .upload_shop_logo(UploadShopLogoRequest {
            shop_id,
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

    Ok(Envelope::ok(ShopLogoReply {
        logo_url: reply.logo_url,
    }))
}

fn shop_response(
    status: Option<BusinessStatus>,
    shop: Option<MerchantShopDetail>,
) -> Result<Envelope<ShopReply>, ApiError> {
    let Some(status) = status else {
        return Err(ApiError::internal(
            "身份服务（identity）返回的数据缺少状态字段（status）",
        ));
    };
    if status.code != 0 {
        return Ok(Envelope::business(status));
    }

    let Some(shop) = shop else {
        return Err(ApiError::internal(
            "身份服务（identity）返回的数据缺少店铺（shop）",
        ));
    };

    Ok(Envelope::ok(ShopReply {
        id: shop.id,
        name: shop.name,
        description: shop.description,
        logo_url: shop.logo_url,
        status: shop.status,
        created_at: shop.created_at,
        updated_at: shop.updated_at,
    }))
}
