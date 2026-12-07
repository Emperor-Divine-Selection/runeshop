use axum::{
    Extension,
    extract::{Path, Query, State},
};
use common::response::Meta;
use serde::{Deserialize, Serialize};
use tonic::metadata::MetadataValue;

use super::common::{attach_merchant_metadata, fetch_shop_id};
use crate::{
    grpc::catalog::{
        AddProductSkuRequest, ArchiveProductRequest, CreateProductAttribute, CreateProductImage,
        CreateProductRequest, CreateProductSku, DeleteProductSkuRequest, GetMerchantProductRequest,
        ListMerchantProductsRequest, MerchantProductDetail, OffShelfProductRequest,
        PublishProductRequest, ReplaceProductAttributesRequest, ReplaceProductImagesRequest,
        RestoreProductRequest, UpdateMerchantProductRequest, UpdateProductSkuPriceRequest,
        UpdateProductSkuRequest, UploadProductImageRequest,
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

#[derive(Deserialize)]
pub struct ListProductsQuery {
    #[serde(default)]
    pub status: String,
    #[serde(default)]
    pub archived: Option<bool>,
    /// 商品名 / 副标题 / SKU 编码
    #[serde(default)]
    pub keyword: String,
    #[serde(default = "default_page")]
    pub page: i32,
    #[serde(default = "default_page_size")]
    pub page_size: i32,
}

fn default_page() -> i32 {
    1
}

fn default_page_size() -> i32 {
    20
}

#[derive(Serialize)]
pub struct ProductListReply {
    pub items: Vec<ProductListItemReply>,
}

#[derive(Serialize)]
pub struct ProductListItemReply {
    pub id: String,
    pub name: String,
    pub subtitle: String,
    pub status: String,
    pub archived: bool,
    pub cover_image_url: String,
    pub min_price_cents: i32,
    pub max_price_cents: i32,
    pub sku_count: i64,
    pub created_at: String,
    pub updated_at: String,
}

pub async fn list_products(
    State(state): State<GatewayState>,
    Extension(current): Extension<CurrentUser>,
    Query(query): Query<ListProductsQuery>,
) -> Result<Envelope<ProductListReply>, ApiError> {
    let shop_id = match fetch_shop_id(&state, &current).await? {
        Ok(shop_id) => shop_id,
        Err(status) => return Ok(Envelope::business(status)),
    };

    let mut request = tonic::Request::new(ListMerchantProductsRequest {
        status: query.status,
        archived: query.archived.unwrap_or(false),
        keyword: query.keyword,
        page: query.page,
        page_size: query.page_size,
    });
    attach_merchant_metadata(&mut request, &shop_id, &current.id)?;

    let reply = state
        .catalog
        .clone()
        .list_merchant_products(request)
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

    let items = reply
        .items
        .into_iter()
        .map(|item| ProductListItemReply {
            id: item.id,
            name: item.name,
            subtitle: item.subtitle,
            status: item.product_status,
            archived: item.archived,
            cover_image_url: item.cover_image_url,
            min_price_cents: item.min_price_cents,
            max_price_cents: item.max_price_cents,
            sku_count: item.sku_count,
            created_at: item.created_at,
            updated_at: item.updated_at,
        })
        .collect();

    let meta = Meta {
        total: Some(reply.total as u64),
        page: Some(reply.page as u64),
        page_size: Some(reply.page_size as u64),
    };

    Ok(Envelope::ok_with_meta(ProductListReply { items }, meta))
}

#[derive(Serialize)]
pub struct ProductDetailReply {
    pub id: String,
    pub shop_id: String,
    pub category: ProductCategoryReply,
    pub brand: Option<ProductBrandReply>,
    pub name: String,
    pub subtitle: String,
    pub description: String,
    pub status: String,
    pub archived: bool,
    pub forced_off_shelf: bool,
    pub forced_off_shelf_reason: String,
    pub forced_off_shelf_at: String,
    pub forced_off_shelf_by: String,
    pub images: Vec<ProductDetailImageReply>,
    pub skus: Vec<ProductSkuReply>,
    pub attributes: Vec<ProductAttributeReply>,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Serialize)]
pub struct ProductCategoryReply {
    pub id: String,
    pub name: String,
}

#[derive(Serialize)]
pub struct ProductBrandReply {
    pub id: String,
    pub name: String,
}

#[derive(Serialize)]
pub struct ProductDetailImageReply {
    pub image_key: String,
    pub image_url: String,
    pub sort_order: i32,
    pub is_cover: bool,
}

#[derive(Serialize)]
pub struct ProductSkuReply {
    pub id: String,
    pub sku_code: String,
    pub spec_values: Vec<ProductSpecValueReply>,
    pub price_cents: i32,
    pub original_price_cents: Option<i32>,
    pub status: String,
}

#[derive(Serialize)]
pub struct ProductSpecValueReply {
    pub group_id: String,
    pub group_name: String,
    pub value_id: String,
    pub value: String,
}

#[derive(Serialize)]
pub struct ProductAttributeReply {
    pub attribute_id: String,
    pub name: String,
    pub input_type: String,
    pub value: String,
}

pub async fn get_product(
    State(state): State<GatewayState>,
    Extension(current): Extension<CurrentUser>,
    Path(product_id): Path<String>,
) -> Result<Envelope<ProductDetailReply>, ApiError> {
    let shop_id = match fetch_shop_id(&state, &current).await? {
        Ok(shop_id) => shop_id,
        Err(status) => return Ok(Envelope::business(status)),
    };

    let mut request = tonic::Request::new(GetMerchantProductRequest { product_id });
    attach_merchant_metadata(&mut request, &shop_id, &current.id)?;

    let reply = state
        .catalog
        .clone()
        .get_merchant_product(request)
        .await?
        .into_inner();

    product_detail_response(reply.status, reply.product)
}

#[derive(Deserialize)]
pub struct UpdateProductBody {
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub subtitle: Option<String>,
    #[serde(default)]
    pub description: Option<String>,
    /// 不传 = 不改；传空串 = 清空
    #[serde(default)]
    pub brand_id: Option<String>,
}

pub async fn update_product(
    State(state): State<GatewayState>,
    Extension(current): Extension<CurrentUser>,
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

    let reply = state
        .catalog
        .clone()
        .update_merchant_product(request)
        .await?
        .into_inner();

    product_detail_response(reply.status, reply.product)
}

#[derive(Deserialize)]
pub struct ReplaceAttributesBody {
    #[serde(default)]
    pub attributes: Vec<CreateProductAttributeBody>,
}

pub async fn replace_product_attributes(
    State(state): State<GatewayState>,
    Extension(current): Extension<CurrentUser>,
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

    let reply = state
        .catalog
        .clone()
        .replace_product_attributes(request)
        .await?
        .into_inner();

    product_detail_response(reply.status, reply.product)
}

#[derive(Deserialize)]
pub struct ReplaceImagesBody {
    #[serde(default)]
    pub images: Vec<CreateProductImageBody>,
}

pub async fn replace_product_images(
    State(state): State<GatewayState>,
    Extension(current): Extension<CurrentUser>,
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

    let reply = state
        .catalog
        .clone()
        .replace_product_images(request)
        .await?
        .into_inner();

    product_detail_response(reply.status, reply.product)
}

#[derive(Deserialize)]
pub struct AddSkuBody {
    #[serde(default)]
    pub sku_code: Option<String>,
    #[serde(default)]
    pub spec_value_ids: Vec<String>,
    pub price_cents: i32,
    #[serde(default)]
    pub original_price_cents: Option<i32>,
}

pub async fn add_product_sku(
    State(state): State<GatewayState>,
    Extension(current): Extension<CurrentUser>,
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

    let reply = state
        .catalog
        .clone()
        .add_product_sku(request)
        .await?
        .into_inner();

    product_detail_response(reply.status, reply.product)
}

#[derive(Deserialize)]
pub struct UpdateSkuBody {
    #[serde(default)]
    pub sku_code: Option<String>,
    #[serde(default)]
    pub status: Option<String>,
}

#[derive(Deserialize)]
pub struct UpdateSkuPriceBody {
    #[serde(default)]
    pub price_cents: Option<i32>,
    /// 0 = 清空划线价
    #[serde(default)]
    pub original_price_cents: Option<i32>,
}

pub async fn update_product_sku(
    State(state): State<GatewayState>,
    Extension(current): Extension<CurrentUser>,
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
    Path(sku_id): Path<String>,
) -> Result<Envelope<ProductDetailReply>, ApiError> {
    let shop_id = match fetch_shop_id(&state, &current).await? {
        Ok(shop_id) => shop_id,
        Err(status) => return Ok(Envelope::business(status)),
    };

    let mut request = tonic::Request::new(DeleteProductSkuRequest { sku_id });
    attach_merchant_metadata(&mut request, &shop_id, &current.id)?;

    let reply = state
        .catalog
        .clone()
        .delete_product_sku(request)
        .await?
        .into_inner();

    product_detail_response(reply.status, reply.product)
}

pub async fn archive_product(
    State(state): State<GatewayState>,
    Extension(current): Extension<CurrentUser>,
    Path(product_id): Path<String>,
) -> Result<Envelope<ProductDetailReply>, ApiError> {
    let shop_id = match fetch_shop_id(&state, &current).await? {
        Ok(shop_id) => shop_id,
        Err(status) => return Ok(Envelope::business(status)),
    };

    let mut request = tonic::Request::new(ArchiveProductRequest { product_id });
    attach_merchant_metadata(&mut request, &shop_id, &current.id)?;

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
    Path(product_id): Path<String>,
) -> Result<Envelope<ProductDetailReply>, ApiError> {
    let shop_id = match fetch_shop_id(&state, &current).await? {
        Ok(shop_id) => shop_id,
        Err(status) => return Ok(Envelope::business(status)),
    };

    let mut request = tonic::Request::new(RestoreProductRequest { product_id });
    attach_merchant_metadata(&mut request, &shop_id, &current.id)?;

    let reply = state
        .catalog
        .clone()
        .restore_product(request)
        .await?
        .into_inner();

    product_detail_response(reply.status, reply.product)
}

fn product_detail_response(
    status: Option<crate::grpc::catalog::BusinessStatus>,
    product: Option<MerchantProductDetail>,
) -> Result<Envelope<ProductDetailReply>, ApiError> {
    let Some(status) = status else {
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

    let Some(product) = product else {
        return Err(ApiError::internal(
            "商品服务（catalog）返回的数据缺少商品（product）",
        ));
    };

    Ok(Envelope::ok(to_detail_reply(product)))
}

pub(crate) fn to_detail_reply(product: MerchantProductDetail) -> ProductDetailReply {
    let brand = if product.brand_id.is_empty() {
        None
    } else {
        Some(ProductBrandReply {
            id: product.brand_id,
            name: product.brand_name,
        })
    };

    ProductDetailReply {
        id: product.id,
        shop_id: product.shop_id,
        category: ProductCategoryReply {
            id: product.category_id,
            name: product.category_name,
        },
        brand,
        name: product.name,
        subtitle: product.subtitle,
        description: product.description,
        status: product.product_status,
        archived: product.archived,
        forced_off_shelf: product.forced_off_shelf,
        forced_off_shelf_reason: product.forced_off_shelf_reason,
        forced_off_shelf_at: product.forced_off_shelf_at,
        forced_off_shelf_by: product.forced_off_shelf_by,
        images: product
            .images
            .into_iter()
            .map(|image| ProductDetailImageReply {
                image_key: image.image_key,
                image_url: image.image_url,
                sort_order: image.sort_order,
                is_cover: image.is_cover,
            })
            .collect(),
        skus: product
            .skus
            .into_iter()
            .map(|sku| ProductSkuReply {
                id: sku.id,
                sku_code: sku.sku_code,
                spec_values: sku
                    .spec_values
                    .into_iter()
                    .map(|spec| ProductSpecValueReply {
                        group_id: spec.group_id,
                        group_name: spec.group_name,
                        value_id: spec.value_id,
                        value: spec.value,
                    })
                    .collect(),
                price_cents: sku.price_cents,
                original_price_cents: sku.original_price_cents,
                status: sku.sku_status,
            })
            .collect(),
        attributes: product
            .attributes
            .into_iter()
            .map(|attribute| ProductAttributeReply {
                attribute_id: attribute.attribute_id,
                name: attribute.name,
                input_type: attribute.input_type,
                value: attribute.value,
            })
            .collect(),
        created_at: product.created_at,
        updated_at: product.updated_at,
    }
}
