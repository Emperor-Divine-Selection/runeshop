use axum::{
    Extension,
    extract::{Path, State},
    http::HeaderMap,
};

use crate::{
    grpc::catalog::{
        CreateProductAttribute, CreateProductImage, ReplaceProductAttributesRequest,
        ReplaceProductImagesRequest, UpdateMerchantProductRequest,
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
use super::types::{
    ProductDetailReply, ReplaceAttributesBody, ReplaceImagesBody, UpdateProductBody,
};

pub async fn update_product(
    State(state): State<GatewayState>,
    Extension(current): Extension<CurrentUser>,
    ClientIp(ip): ClientIp,
    headers: HeaderMap,
    Path(product_id): Path<String>,
    ApiJson(body): ApiJson<UpdateProductBody>,
) -> Result<Envelope<ProductDetailReply>, ApiError> {
    let shop_id = match fetch_shop_id(&state, &current).await? {
        Ok(shop_id) => shop_id,
        Err(status) => return Ok(Envelope::business(status)),
    };

    let mut request = tonic::Request::new(UpdateMerchantProductRequest {
        product_id,
        name: body.name,
        subtitle: body.subtitle,
        description: body.description,
        brand_id: body.brand_id,
    });
    attach_merchant_metadata(&mut request, &shop_id, &current.id)?;
    attach_audit_metadata(&mut request, &current, ip, &headers);

    let reply = state
        .catalog
        .clone()
        .update_merchant_product(request)
        .await?
        .into_inner();

    product_detail_response(reply.status, reply.product)
}

pub async fn replace_product_attributes(
    State(state): State<GatewayState>,
    Extension(current): Extension<CurrentUser>,
    ClientIp(ip): ClientIp,
    headers: HeaderMap,
    Path(product_id): Path<String>,
    ApiJson(body): ApiJson<ReplaceAttributesBody>,
) -> Result<Envelope<ProductDetailReply>, ApiError> {
    let shop_id = match fetch_shop_id(&state, &current).await? {
        Ok(shop_id) => shop_id,
        Err(status) => return Ok(Envelope::business(status)),
    };

    let attributes = body
        .attributes
        .into_iter()
        .map(|attribute| CreateProductAttribute {
            attribute_id: attribute.attribute_id,
            option_id: attribute.option_id.unwrap_or_default(),
            value_text: attribute.value_text.unwrap_or_default(),
        })
        .collect();

    let mut request = tonic::Request::new(ReplaceProductAttributesRequest {
        product_id,
        attributes,
    });
    attach_merchant_metadata(&mut request, &shop_id, &current.id)?;
    attach_audit_metadata(&mut request, &current, ip, &headers);

    let reply = state
        .catalog
        .clone()
        .replace_product_attributes(request)
        .await?
        .into_inner();

    product_detail_response(reply.status, reply.product)
}

pub async fn replace_product_images(
    State(state): State<GatewayState>,
    Extension(current): Extension<CurrentUser>,
    ClientIp(ip): ClientIp,
    headers: HeaderMap,
    Path(product_id): Path<String>,
    ApiJson(body): ApiJson<ReplaceImagesBody>,
) -> Result<Envelope<ProductDetailReply>, ApiError> {
    let shop_id = match fetch_shop_id(&state, &current).await? {
        Ok(shop_id) => shop_id,
        Err(status) => return Ok(Envelope::business(status)),
    };

    let images = body
        .images
        .into_iter()
        .map(|image| CreateProductImage {
            image_key: image.image_key,
            sort_order: image.sort_order,
            is_cover: image.is_cover,
        })
        .collect();

    let mut request = tonic::Request::new(ReplaceProductImagesRequest { product_id, images });
    attach_merchant_metadata(&mut request, &shop_id, &current.id)?;
    attach_audit_metadata(&mut request, &current, ip, &headers);

    let reply = state
        .catalog
        .clone()
        .replace_product_images(request)
        .await?
        .into_inner();

    product_detail_response(reply.status, reply.product)
}
