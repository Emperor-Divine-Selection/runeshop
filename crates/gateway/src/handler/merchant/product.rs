use axum::{Extension, extract::State};
use serde::{Deserialize, Serialize};
use tonic::metadata::MetadataValue;

use crate::{
    grpc::catalog::{CreateProductRequest, UploadProductCoverRequest},
    grpc::{BusinessStatus, GetMerchantRequest},
    middleware::CurrentUser,
    state::GatewayState,
    transport::error::ApiError,
    transport::extract::{ApiBytes, ApiJson},
    transport::response::Envelope,
};

#[derive(Deserialize)]
pub struct CreateProductBody {
    pub category_id: String,
    #[serde(default)]
    pub brand_id: Option<String>,
    pub name: String,
    #[serde(default)]
    pub subtitle: Option<String>,
    #[serde(default)]
    pub description: Option<String>,
}

#[derive(Serialize)]
pub struct ProductReply {
    pub id: String,
    pub shop_id: String,
    pub category_id: String,
    pub brand_id: String,
    pub name: String,
    pub subtitle: String,
    pub description: String,
    pub status: String,
    pub created_at: String,
    pub updated_at: String,
}

/// 创建商品：shop_id 从 identity 查，商品字段写进 catalog。
///
/// 权限中间件已经查过一次 GetMerchant；这里为了拿 shop_id 再查一次，
/// 以后可以把 shop_id 放进 CurrentUser，省掉这一跳。
pub async fn create_product(
    State(state): State<GatewayState>,
    Extension(current): Extension<CurrentUser>,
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

#[derive(Serialize)]
pub struct ProductCoverReply {
    pub cover_image_key: String,
    pub cover_image_url: String,
}

/// 上传商品封面：先拿 key / url，再把它传给创建商品接口。
pub async fn upload_product_cover(
    State(state): State<GatewayState>,
    Extension(current): Extension<CurrentUser>,
    ApiBytes(bytes): ApiBytes,
) -> Result<Envelope<ProductCoverReply>, ApiError> {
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

    let mut request = tonic::Request::new(UploadProductCoverRequest {
        image: bytes.to_vec(),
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

    let mut catalog = state.catalog.clone();
    let reply = catalog.upload_product_cover(request).await?.into_inner();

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

    Ok(Envelope::ok(ProductCoverReply {
        cover_image_key: reply.cover_image_key,
        cover_image_url: reply.cover_image_url,
    }))
}
