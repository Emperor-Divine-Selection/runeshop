use axum::{
    Extension,
    extract::{Path, State},
    http::HeaderMap,
};

use crate::{
    grpc::BusinessStatus,
    grpc::catalog::{
        ArchiveProductRequest, OffShelfProductRequest, PublishProductRequest, RestoreProductRequest,
    },
    middleware::CurrentUser,
    state::GatewayState,
    transport::client_ip::ClientIp,
    transport::error::ApiError,
    transport::response::Envelope,
};

use super::super::common::{attach_audit_metadata, attach_merchant_metadata, fetch_shop_id};
use super::mapping::product_detail_response;
use super::types::{ProductDetailReply, ProductStatusReply};

pub async fn publish_product(
    State(state): State<GatewayState>,
    Extension(current): Extension<CurrentUser>,
    ClientIp(ip): ClientIp,
    headers: HeaderMap,
    Path(product_id): Path<String>,
) -> Result<Envelope<ProductStatusReply>, ApiError> {
    let shop_id = match fetch_shop_id(&state, &current).await? {
        Ok(shop_id) => shop_id,
        Err(status) => return Ok(Envelope::business(status)),
    };

    let mut request = tonic::Request::new(PublishProductRequest { product_id });
    attach_merchant_metadata(&mut request, &shop_id, &current.id)?;
    attach_audit_metadata(&mut request, &current, ip, &headers);

    let reply = state
        .catalog
        .clone()
        .publish_product(request)
        .await?
        .into_inner();

    let Some(status) = reply.status else {
        return Err(ApiError::internal(
            "商品服务（catalog）返回的数据缺少状态字段（status）",
        ));
    };
    if status.code != 0 {
        return Ok(Envelope::business(BusinessStatus {
            code: status.code,
            message: status.message,
        }));
    }

    Ok(Envelope::ok(ProductStatusReply {
        id: reply.id,
        status: reply.product_status,
    }))
}

pub async fn off_shelf_product(
    State(state): State<GatewayState>,
    Extension(current): Extension<CurrentUser>,
    ClientIp(ip): ClientIp,
    headers: HeaderMap,
    Path(product_id): Path<String>,
) -> Result<Envelope<ProductStatusReply>, ApiError> {
    let shop_id = match fetch_shop_id(&state, &current).await? {
        Ok(shop_id) => shop_id,
        Err(status) => return Ok(Envelope::business(status)),
    };

    let mut request = tonic::Request::new(OffShelfProductRequest { product_id });
    attach_merchant_metadata(&mut request, &shop_id, &current.id)?;
    attach_audit_metadata(&mut request, &current, ip, &headers);

    let reply = state
        .catalog
        .clone()
        .off_shelf_product(request)
        .await?
        .into_inner();

    let Some(status) = reply.status else {
        return Err(ApiError::internal(
            "商品服务（catalog）返回的数据缺少状态字段（status）",
        ));
    };
    if status.code != 0 {
        return Ok(Envelope::business(BusinessStatus {
            code: status.code,
            message: status.message,
        }));
    }

    Ok(Envelope::ok(ProductStatusReply {
        id: reply.id,
        status: reply.product_status,
    }))
}

pub async fn archive_product(
    State(state): State<GatewayState>,
    Extension(current): Extension<CurrentUser>,
    ClientIp(ip): ClientIp,
    headers: HeaderMap,
    Path(product_id): Path<String>,
) -> Result<Envelope<ProductDetailReply>, ApiError> {
    let shop_id = match fetch_shop_id(&state, &current).await? {
        Ok(shop_id) => shop_id,
        Err(status) => return Ok(Envelope::business(status)),
    };

    let mut request = tonic::Request::new(ArchiveProductRequest { product_id });
    attach_merchant_metadata(&mut request, &shop_id, &current.id)?;
    attach_audit_metadata(&mut request, &current, ip, &headers);

    let reply = state
        .catalog
        .clone()
        .archive_product(request)
        .await?
        .into_inner();

    product_detail_response(reply.status, reply.product)
}

pub async fn restore_product(
    State(state): State<GatewayState>,
    Extension(current): Extension<CurrentUser>,
    ClientIp(ip): ClientIp,
    headers: HeaderMap,
    Path(product_id): Path<String>,
) -> Result<Envelope<ProductDetailReply>, ApiError> {
    let shop_id = match fetch_shop_id(&state, &current).await? {
        Ok(shop_id) => shop_id,
        Err(status) => return Ok(Envelope::business(status)),
    };

    let mut request = tonic::Request::new(RestoreProductRequest { product_id });
    attach_merchant_metadata(&mut request, &shop_id, &current.id)?;
    attach_audit_metadata(&mut request, &current, ip, &headers);

    let reply = state
        .catalog
        .clone()
        .restore_product(request)
        .await?
        .into_inner();

    product_detail_response(reply.status, reply.product)
}
