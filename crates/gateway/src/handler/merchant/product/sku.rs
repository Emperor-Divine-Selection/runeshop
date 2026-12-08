use axum::{
    Extension,
    extract::{Path, State},
    http::HeaderMap,
};

use crate::{
    grpc::catalog::{
        AddProductSkuRequest, DeleteProductSkuRequest, UpdateProductSkuPriceRequest,
        UpdateProductSkuRequest,
    },
    middleware::CurrentUser,
    state::GatewayState,
    transport::client_ip::ClientIp,
    transport::error::ApiError,
    transport::extract::ApiJson,
    transport::response::Envelope,
};

use super::super::common::{attach_audit_metadata, attach_merchant_metadata, fetch_shop_id};
use super::mapping::product_detail_response;
use super::types::{AddSkuBody, ProductDetailReply, UpdateSkuBody, UpdateSkuPriceBody};

pub async fn add_product_sku(
    State(state): State<GatewayState>,
    Extension(current): Extension<CurrentUser>,
    ClientIp(ip): ClientIp,
    headers: HeaderMap,
    Path(product_id): Path<String>,
    ApiJson(body): ApiJson<AddSkuBody>,
) -> Result<Envelope<ProductDetailReply>, ApiError> {
    let shop_id = match fetch_shop_id(&state, &current).await? {
        Ok(shop_id) => shop_id,
        Err(status) => return Ok(Envelope::business(status)),
    };

    let mut request = tonic::Request::new(AddProductSkuRequest {
        product_id,
        sku_code: body.sku_code.unwrap_or_default(),
        spec_value_ids: body.spec_value_ids,
        price_cents: body.price_cents,
        original_price_cents: body.original_price_cents,
    });
    attach_merchant_metadata(&mut request, &shop_id, &current.id)?;
    attach_audit_metadata(&mut request, &current, ip, &headers);

    let reply = state
        .catalog
        .clone()
        .add_product_sku(request)
        .await?
        .into_inner();

    product_detail_response(reply.status, reply.product)
}

pub async fn update_product_sku(
    State(state): State<GatewayState>,
    Extension(current): Extension<CurrentUser>,
    ClientIp(ip): ClientIp,
    headers: HeaderMap,
    Path(sku_id): Path<String>,
    ApiJson(body): ApiJson<UpdateSkuBody>,
) -> Result<Envelope<ProductDetailReply>, ApiError> {
    let shop_id = match fetch_shop_id(&state, &current).await? {
        Ok(shop_id) => shop_id,
        Err(status) => return Ok(Envelope::business(status)),
    };

    let mut request = tonic::Request::new(UpdateProductSkuRequest {
        sku_id,
        sku_code: body.sku_code,
        sku_status: body.status,
    });
    attach_merchant_metadata(&mut request, &shop_id, &current.id)?;
    attach_audit_metadata(&mut request, &current, ip, &headers);

    let reply = state
        .catalog
        .clone()
        .update_product_sku(request)
        .await?
        .into_inner();

    product_detail_response(reply.status, reply.product)
}

pub async fn update_product_sku_price(
    State(state): State<GatewayState>,
    Extension(current): Extension<CurrentUser>,
    ClientIp(ip): ClientIp,
    headers: HeaderMap,
    Path(sku_id): Path<String>,
    ApiJson(body): ApiJson<UpdateSkuPriceBody>,
) -> Result<Envelope<ProductDetailReply>, ApiError> {
    let shop_id = match fetch_shop_id(&state, &current).await? {
        Ok(shop_id) => shop_id,
        Err(status) => return Ok(Envelope::business(status)),
    };

    let mut request = tonic::Request::new(UpdateProductSkuPriceRequest {
        sku_id,
        price_cents: body.price_cents,
        original_price_cents: body.original_price_cents,
    });
    attach_merchant_metadata(&mut request, &shop_id, &current.id)?;
    attach_audit_metadata(&mut request, &current, ip, &headers);

    let reply = state
        .catalog
        .clone()
        .update_product_sku_price(request)
        .await?
        .into_inner();

    product_detail_response(reply.status, reply.product)
}
pub async fn delete_product_sku(
    State(state): State<GatewayState>,
    Extension(current): Extension<CurrentUser>,
    ClientIp(ip): ClientIp,
    headers: HeaderMap,
    Path(sku_id): Path<String>,
) -> Result<Envelope<ProductDetailReply>, ApiError> {
    let shop_id = match fetch_shop_id(&state, &current).await? {
        Ok(shop_id) => shop_id,
        Err(status) => return Ok(Envelope::business(status)),
    };

    let mut request = tonic::Request::new(DeleteProductSkuRequest { sku_id });
    attach_merchant_metadata(&mut request, &shop_id, &current.id)?;
    attach_audit_metadata(&mut request, &current, ip, &headers);

    let reply = state
        .catalog
        .clone()
        .delete_product_sku(request)
        .await?
        .into_inner();

    product_detail_response(reply.status, reply.product)
}
