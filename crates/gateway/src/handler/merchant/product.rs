use axum::{
    Extension,
    extract::{Path, State},
};
use serde::{Deserialize, Serialize};
use tonic::metadata::MetadataValue;

use crate::{
    grpc::catalog::{
        CreateProductAttribute, CreateProductImage, CreateProductRequest, CreateProductSku,
        OffShelfProductRequest, PublishProductRequest, UploadProductImageRequest,
    },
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
    #[serde(default)]
    pub images: Vec<CreateProductImageBody>,
    #[serde(default)]
    pub skus: Vec<CreateProductSkuBody>,
    #[serde(default)]
    pub attributes: Vec<CreateProductAttributeBody>,
}

#[derive(Deserialize)]
pub struct CreateProductImageBody {
    pub image_key: String,
    #[serde(default)]
    pub sort_order: i32,
    #[serde(default)]
    pub is_cover: bool,
}

#[derive(Deserialize)]
pub struct CreateProductSkuBody {
    #[serde(default)]
    pub sku_code: Option<String>,
    #[serde(default)]
    pub spec_value_ids: Vec<String>,
    pub price_cents: i32,
    #[serde(default)]
    pub original_price_cents: Option<i32>,
}

#[derive(Deserialize)]
pub struct CreateProductAttributeBody {
    pub attribute_id: String,
    #[serde(default)]
    pub option_id: Option<String>,
    #[serde(default)]
    pub value_text: Option<String>,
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
pub struct ProductImageReply {
    pub image_key: String,
    pub image_url: String,
}

/// 上传商品图片：先拿 key / url，再把它放进创建商品的 images 列表。
pub async fn upload_product_image(
    State(state): State<GatewayState>,
    Extension(current): Extension<CurrentUser>,
    ApiBytes(bytes): ApiBytes,
) -> Result<Envelope<ProductImageReply>, ApiError> {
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

    let mut request = tonic::Request::new(UploadProductImageRequest {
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
    let reply = catalog.upload_product_image(request).await?.into_inner();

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

    Ok(Envelope::ok(ProductImageReply {
        image_key: reply.image_key,
        image_url: reply.image_url,
    }))
}

#[derive(Serialize)]
pub struct ProductStatusReply {
    pub id: String,
    pub status: String,
}

pub async fn publish_product(
    State(state): State<GatewayState>,
    Extension(current): Extension<CurrentUser>,
    Path(product_id): Path<String>,
) -> Result<Envelope<ProductStatusReply>, ApiError> {
    let shop_id = match fetch_shop_id(&state, &current).await? {
        Ok(shop_id) => shop_id,
        Err(status) => return Ok(Envelope::business(status)),
    };

    let mut request = tonic::Request::new(PublishProductRequest { product_id });
    attach_merchant_metadata(&mut request, &shop_id, &current.id)?;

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
    Path(product_id): Path<String>,
) -> Result<Envelope<ProductStatusReply>, ApiError> {
    let shop_id = match fetch_shop_id(&state, &current).await? {
        Ok(shop_id) => shop_id,
        Err(status) => return Ok(Envelope::business(status)),
    };

    let mut request = tonic::Request::new(OffShelfProductRequest { product_id });
    attach_merchant_metadata(&mut request, &shop_id, &current.id)?;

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

async fn fetch_shop_id(
    state: &GatewayState,
    current: &CurrentUser,
) -> Result<Result<String, BusinessStatus>, ApiError> {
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
        return Ok(Err(BusinessStatus {
            code: status.code,
            message: status.message,
        }));
    }

    Ok(Ok(merchant.shop_id))
}

fn attach_merchant_metadata<T>(
    request: &mut tonic::Request<T>,
    shop_id: &str,
    merchant_id: &str,
) -> Result<(), ApiError> {
    let shop_id = MetadataValue::try_from(shop_id)
        .map_err(|_| ApiError::internal("店铺编号无法写入 gRPC metadata"))?;
    request
        .metadata_mut()
        .insert(common::metadata::SHOP_ID, shop_id);

    let merchant_id = MetadataValue::try_from(merchant_id)
        .map_err(|_| ApiError::internal("商户编号无法写入 gRPC metadata"))?;
    request
        .metadata_mut()
        .insert(common::metadata::MERCHANT_ID, merchant_id);

    Ok(())
}
