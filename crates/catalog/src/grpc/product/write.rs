use tonic::{Request, Response, Status};

use super::convert::{to_attribute_input, to_image_input, to_sku_input};
use super::mapping::to_product_detail;
use crate::grpc::common::{
    audit_context, non_empty, ok_status, product_status_label, required_metadata_uuid,
    to_business_status, to_transport_status,
};
use crate::grpc::{
    AddProductSkuRequest, AddProductSkuResponse, CreateProductRequest, CreateProductResponse,
    DeleteProductSkuRequest, DeleteProductSkuResponse, ReplaceProductAttributesRequest,
    ReplaceProductAttributesResponse, ReplaceProductImagesRequest, ReplaceProductImagesResponse,
    UpdateMerchantProductRequest, UpdateMerchantProductResponse, UpdateProductSkuPriceRequest,
    UpdateProductSkuPriceResponse, UpdateProductSkuRequest, UpdateProductSkuResponse,
};
use crate::service::product::{
    self, CreateProductInput, CreateProductSkuInput, UpdateProductInput, UpdateSkuInput,
    UpdateSkuPriceInput,
};
use crate::state::CatalogState;

pub async fn create_product(
    state: &CatalogState,
    request: Request<CreateProductRequest>,
) -> Result<Response<CreateProductResponse>, Status> {
    let metadata = request.metadata();
    let shop_id = required_metadata_uuid(metadata, common::metadata::SHOP_ID, "店铺编号")?;
    let merchant_id = required_metadata_uuid(metadata, common::metadata::MERCHANT_ID, "商户编号")?;
    let audit_ctx = audit_context(metadata)?;

    let input = request.into_inner();
    tracing::info!(%shop_id, %merchant_id, "创建商品");

    let result = product::create_product(
        &state.db,
        shop_id,
        CreateProductInput {
            category_id: input.category_id,
            brand_id: non_empty(input.brand_id),
            name: input.name,
            subtitle: non_empty(input.subtitle),
            description: non_empty(input.description),
            images: input.images.into_iter().map(to_image_input).collect(),
            skus: input.skus.into_iter().map(to_sku_input).collect(),
            attributes: input
                .attributes
                .into_iter()
                .map(to_attribute_input)
                .collect(),
        },
        &audit_ctx,
    )
    .await;

    match result {
        Ok(product) => Ok(Response::new(CreateProductResponse {
            status: Some(ok_status()),
            id: product.id.to_string(),
            shop_id: product.shop_id.to_string(),
            category_id: product.category_id.to_string(),
            brand_id: product
                .brand_id
                .map(|id| id.to_string())
                .unwrap_or_default(),
            name: product.name,
            subtitle: product.subtitle.unwrap_or_default(),
            description: product.description.unwrap_or_default(),
            product_status: product_status_label(product.status).to_owned(),
            created_at: product.created_at.to_rfc3339(),
            updated_at: product.updated_at.to_rfc3339(),
        })),
        Err(err) => match to_business_status(&err) {
            Some(status) => Ok(Response::new(CreateProductResponse {
                status: Some(status),
                ..Default::default()
            })),
            None => Err(to_transport_status(err)),
        },
    }
}

pub async fn update_merchant_product(
    state: &CatalogState,
    request: Request<UpdateMerchantProductRequest>,
) -> Result<Response<UpdateMerchantProductResponse>, Status> {
    let metadata = request.metadata();
    let shop_id = required_metadata_uuid(metadata, common::metadata::SHOP_ID, "店铺编号")?;
    let merchant_id = required_metadata_uuid(metadata, common::metadata::MERCHANT_ID, "商户编号")?;
    let audit_ctx = audit_context(metadata)?;

    let input = request.into_inner();
    tracing::info!(%shop_id, %merchant_id, product_id = %input.product_id, "编辑商品");

    let result = product::update_product(
        &state.db,
        shop_id,
        &input.product_id,
        UpdateProductInput {
            name: input.name,
            subtitle: input.subtitle,
            description: input.description,
            brand_id: input.brand_id,
        },
        &audit_ctx,
    )
    .await;

    match result {
        Ok(detail) => Ok(Response::new(UpdateMerchantProductResponse {
            status: Some(ok_status()),
            product: Some(to_product_detail(state.media.as_ref(), detail)),
        })),
        Err(err) => match to_business_status(&err) {
            Some(status) => Ok(Response::new(UpdateMerchantProductResponse {
                status: Some(status),
                ..Default::default()
            })),
            None => Err(to_transport_status(err)),
        },
    }
}

pub async fn replace_product_attributes(
    state: &CatalogState,
    request: Request<ReplaceProductAttributesRequest>,
) -> Result<Response<ReplaceProductAttributesResponse>, Status> {
    let metadata = request.metadata();
    let shop_id = required_metadata_uuid(metadata, common::metadata::SHOP_ID, "店铺编号")?;
    let merchant_id = required_metadata_uuid(metadata, common::metadata::MERCHANT_ID, "商户编号")?;
    let audit_ctx = audit_context(metadata)?;

    let input = request.into_inner();
    tracing::info!(%shop_id, %merchant_id, product_id = %input.product_id, "替换商品参数");

    let attributes = input
        .attributes
        .into_iter()
        .map(to_attribute_input)
        .collect();

    let result = product::replace_attributes(
        &state.db,
        shop_id,
        &input.product_id,
        attributes,
        &audit_ctx,
    )
    .await;

    match result {
        Ok(detail) => Ok(Response::new(ReplaceProductAttributesResponse {
            status: Some(ok_status()),
            product: Some(to_product_detail(state.media.as_ref(), detail)),
        })),
        Err(err) => match to_business_status(&err) {
            Some(status) => Ok(Response::new(ReplaceProductAttributesResponse {
                status: Some(status),
                ..Default::default()
            })),
            None => Err(to_transport_status(err)),
        },
    }
}

pub async fn replace_product_images(
    state: &CatalogState,
    request: Request<ReplaceProductImagesRequest>,
) -> Result<Response<ReplaceProductImagesResponse>, Status> {
    let metadata = request.metadata();
    let shop_id = required_metadata_uuid(metadata, common::metadata::SHOP_ID, "店铺编号")?;
    let merchant_id = required_metadata_uuid(metadata, common::metadata::MERCHANT_ID, "商户编号")?;
    let audit_ctx = audit_context(metadata)?;

    let input = request.into_inner();
    tracing::info!(%shop_id, %merchant_id, product_id = %input.product_id, "替换商品图集");

    let images = input.images.into_iter().map(to_image_input).collect();
    let result = product::replace_images(
        &state.db,
        state.media.as_ref(),
        shop_id,
        &input.product_id,
        images,
        &audit_ctx,
    )
    .await;

    match result {
        Ok(detail) => Ok(Response::new(ReplaceProductImagesResponse {
            status: Some(ok_status()),
            product: Some(to_product_detail(state.media.as_ref(), detail)),
        })),
        Err(err) => match to_business_status(&err) {
            Some(status) => Ok(Response::new(ReplaceProductImagesResponse {
                status: Some(status),
                ..Default::default()
            })),
            None => Err(to_transport_status(err)),
        },
    }
}

pub async fn add_product_sku(
    state: &CatalogState,
    request: Request<AddProductSkuRequest>,
) -> Result<Response<AddProductSkuResponse>, Status> {
    let metadata = request.metadata();
    let shop_id = required_metadata_uuid(metadata, common::metadata::SHOP_ID, "店铺编号")?;
    let merchant_id = required_metadata_uuid(metadata, common::metadata::MERCHANT_ID, "商户编号")?;
    let audit_ctx = audit_context(metadata)?;

    let input = request.into_inner();
    tracing::info!(%shop_id, %merchant_id, product_id = %input.product_id, "新增 SKU");

    let result = product::add_sku(
        &state.db,
        shop_id,
        &input.product_id,
        CreateProductSkuInput {
            sku_code: non_empty(input.sku_code),
            spec_value_ids: input.spec_value_ids,
            price_cents: input.price_cents,
            original_price_cents: input.original_price_cents,
        },
        &audit_ctx,
    )
    .await;

    match result {
        Ok(detail) => Ok(Response::new(AddProductSkuResponse {
            status: Some(ok_status()),
            product: Some(to_product_detail(state.media.as_ref(), detail)),
        })),
        Err(err) => match to_business_status(&err) {
            Some(status) => Ok(Response::new(AddProductSkuResponse {
                status: Some(status),
                ..Default::default()
            })),
            None => Err(to_transport_status(err)),
        },
    }
}

pub async fn update_product_sku(
    state: &CatalogState,
    request: Request<UpdateProductSkuRequest>,
) -> Result<Response<UpdateProductSkuResponse>, Status> {
    let metadata = request.metadata();
    let shop_id = required_metadata_uuid(metadata, common::metadata::SHOP_ID, "店铺编号")?;
    let merchant_id = required_metadata_uuid(metadata, common::metadata::MERCHANT_ID, "商户编号")?;
    let audit_ctx = audit_context(metadata)?;

    let input = request.into_inner();
    tracing::info!(%shop_id, %merchant_id, sku_id = %input.sku_id, "编辑 SKU");

    let result = product::update_sku(
        &state.db,
        shop_id,
        &input.sku_id,
        UpdateSkuInput {
            sku_code: input.sku_code,
            status: input.sku_status,
        },
        &audit_ctx,
    )
    .await;

    match result {
        Ok(detail) => Ok(Response::new(UpdateProductSkuResponse {
            status: Some(ok_status()),
            product: Some(to_product_detail(state.media.as_ref(), detail)),
        })),
        Err(err) => match to_business_status(&err) {
            Some(status) => Ok(Response::new(UpdateProductSkuResponse {
                status: Some(status),
                ..Default::default()
            })),
            None => Err(to_transport_status(err)),
        },
    }
}

pub async fn update_product_sku_price(
    state: &CatalogState,
    request: Request<UpdateProductSkuPriceRequest>,
) -> Result<Response<UpdateProductSkuPriceResponse>, Status> {
    let metadata = request.metadata();
    let shop_id = required_metadata_uuid(metadata, common::metadata::SHOP_ID, "店铺编号")?;
    let merchant_id = required_metadata_uuid(metadata, common::metadata::MERCHANT_ID, "商户编号")?;
    let audit_ctx = audit_context(metadata)?;

    let input = request.into_inner();
    tracing::info!(%shop_id, %merchant_id, sku_id = %input.sku_id, "编辑 SKU 价格");

    let result = product::update_sku_price(
        &state.db,
        shop_id,
        &input.sku_id,
        UpdateSkuPriceInput {
            price_cents: input.price_cents,
            original_price_cents: input.original_price_cents,
        },
        &audit_ctx,
    )
    .await;

    match result {
        Ok(detail) => Ok(Response::new(UpdateProductSkuPriceResponse {
            status: Some(ok_status()),
            product: Some(to_product_detail(state.media.as_ref(), detail)),
        })),
        Err(err) => match to_business_status(&err) {
            Some(status) => Ok(Response::new(UpdateProductSkuPriceResponse {
                status: Some(status),
                ..Default::default()
            })),
            None => Err(to_transport_status(err)),
        },
    }
}

pub async fn delete_product_sku(
    state: &CatalogState,
    request: Request<DeleteProductSkuRequest>,
) -> Result<Response<DeleteProductSkuResponse>, Status> {
    let metadata = request.metadata();
    let shop_id = required_metadata_uuid(metadata, common::metadata::SHOP_ID, "店铺编号")?;
    let merchant_id = required_metadata_uuid(metadata, common::metadata::MERCHANT_ID, "商户编号")?;
    let audit_ctx = audit_context(metadata)?;

    let input = request.into_inner();
    tracing::info!(%shop_id, %merchant_id, sku_id = %input.sku_id, "删除 SKU");

    let result = product::delete_sku(&state.db, shop_id, &input.sku_id, &audit_ctx).await;

    match result {
        Ok(detail) => Ok(Response::new(DeleteProductSkuResponse {
            status: Some(ok_status()),
            product: Some(to_product_detail(state.media.as_ref(), detail)),
        })),
        Err(err) => match to_business_status(&err) {
            Some(status) => Ok(Response::new(DeleteProductSkuResponse {
                status: Some(status),
                ..Default::default()
            })),
            None => Err(to_transport_status(err)),
        },
    }
}
