use axum::{Extension, extract::State, http::HeaderMap};
use tonic::metadata::MetadataValue;

use crate::{
    grpc::catalog::{
        CreateProductAttribute, CreateProductImage, CreateProductRequest, CreateProductSku,
    },
    grpc::{BusinessStatus, GetMerchantRequest},
    middleware::CurrentUser,
    state::GatewayState,
    transport::client_ip::ClientIp,
    transport::error::ApiError,
    transport::extract::ApiJson,
    transport::response::Envelope,
};

use super::super::common::attach_audit_metadata;
use super::types::{CreateProductBody, ProductReply};

pub async fn create_product(
    State(state): State<GatewayState>,
    Extension(current): Extension<CurrentUser>,
    ClientIp(ip): ClientIp,
    headers: HeaderMap,
    ApiJson(body): ApiJson<CreateProductBody>,
) -> Result<Envelope<ProductReply>, ApiError> {
    let mut identity = state.identity.clone();

    let merchant = identity
        .get_merchant(GetMerchantRequest {
            user_id: current.id.clone(),
        })
        .await?
        .into_inner();

    let Some(status) = merchant.status else {
        return Err(ApiError::internal(
            "身份服务（identity）返回的数据缺少状态字段（status）",
        ));
    };
    if status.code != 0 {
        return Ok(Envelope::business(status));
    }

    let mut request = tonic::Request::new(CreateProductRequest {
        category_id: body.category_id,
        brand_id: body.brand_id.unwrap_or_default(),
        name: body.name,
        subtitle: body.subtitle.unwrap_or_default(),
        description: body.description.unwrap_or_default(),
        images: body
            .images
            .into_iter()
            .map(|image| CreateProductImage {
                image_key: image.image_key,
                sort_order: image.sort_order,
                is_cover: image.is_cover,
            })
            .collect(),
        skus: body
            .skus
            .into_iter()
            .map(|sku| CreateProductSku {
                sku_code: sku.sku_code.unwrap_or_default(),
                spec_value_ids: sku.spec_value_ids,
                price_cents: sku.price_cents,
                original_price_cents: sku.original_price_cents,
            })
            .collect(),
        attributes: body
            .attributes
            .into_iter()
            .map(|attribute| CreateProductAttribute {
                attribute_id: attribute.attribute_id,
                option_id: attribute.option_id.unwrap_or_default(),
                value_text: attribute.value_text.unwrap_or_default(),
            })
            .collect(),
    });

    let shop_id = MetadataValue::try_from(merchant.shop_id.as_str())
        .map_err(|_| ApiError::internal("店铺编号无法写入 gRPC metadata"))?;
    request
        .metadata_mut()
        .insert(common::metadata::SHOP_ID, shop_id);

    let merchant_id = MetadataValue::try_from(current.id.as_str())
        .map_err(|_| ApiError::internal("商户编号无法写入 gRPC metadata"))?;
    request
        .metadata_mut()
        .insert(common::metadata::MERCHANT_ID, merchant_id);

    attach_audit_metadata(&mut request, &current, ip, &headers);

    let mut catalog = state.catalog.clone();
    let reply = catalog.create_product(request).await?.into_inner();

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

    Ok(Envelope::ok(ProductReply {
        id: reply.id,
        shop_id: reply.shop_id,
        category_id: reply.category_id,
        brand_id: reply.brand_id,
        name: reply.name,
        subtitle: reply.subtitle,
        description: reply.description,
        status: reply.product_status,
        created_at: reply.created_at,
        updated_at: reply.updated_at,
    }))
}
