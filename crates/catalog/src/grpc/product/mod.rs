mod mapping;
mod public;

pub use public::{get_public_product, list_public_products};

use tonic::{Request, Response, Status};

use super::common::{
    non_empty, ok_status, product_status_label, required_metadata_uuid, to_business_status,
    to_transport_status,
};
use super::{
    AddProductSkuRequest, AddProductSkuResponse, AllowPublishProductRequest,
    AllowPublishProductResponse, ArchiveProductRequest, ArchiveProductResponse,
    CreateProductAttribute, CreateProductImage, CreateProductRequest, CreateProductResponse,
    CreateProductSku, DeleteProductSkuRequest, DeleteProductSkuResponse,
    ForceOffShelfProductRequest, ForceOffShelfProductResponse, GetMerchantProductRequest,
    GetMerchantProductResponse, GetOperatorProductRequest, GetOperatorProductResponse,
    ListMerchantProductsRequest, ListMerchantProductsResponse, ListOperatorProductsRequest,
    ListOperatorProductsResponse, ListProductModerationLogsRequest,
    ListProductModerationLogsResponse, MerchantProductListItem, OffShelfProductRequest,
    OffShelfProductResponse, OperatorProductListItem, ProductModerationLogItem,
    PublishProductRequest, PublishProductResponse, ReplaceProductAttributesRequest,
    ReplaceProductAttributesResponse, ReplaceProductImagesRequest, ReplaceProductImagesResponse,
    RestoreProductRequest, RestoreProductResponse, UpdateMerchantProductRequest,
    UpdateMerchantProductResponse, UpdateProductSkuPriceRequest, UpdateProductSkuPriceResponse,
    UpdateProductSkuRequest, UpdateProductSkuResponse, UploadProductImageRequest,
    UploadProductImageResponse,
};
use crate::service::cover;
use crate::service::product::{
    self, CreateProductAttributeInput, CreateProductImageInput, CreateProductInput,
    CreateProductSkuInput, ListOperatorProductsInput, ListProductsInput, UpdateProductInput,
    UpdateSkuInput, UpdateSkuPriceInput,
};
use crate::state::CatalogState;
use mapping::to_product_detail;

pub async fn create_product(
    state: &CatalogState,
    request: Request<CreateProductRequest>,
) -> Result<Response<CreateProductResponse>, Status> {
    let metadata = request.metadata();
    let shop_id = required_metadata_uuid(metadata, common::metadata::SHOP_ID, "店铺编号")?;
    let merchant_id = required_metadata_uuid(metadata, common::metadata::MERCHANT_ID, "商户编号")?;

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

    let input = request.into_inner();
    tracing::info!(%shop_id, %merchant_id, product_id = %input.product_id, "替换商品参数");

    let attributes = input
        .attributes
        .into_iter()
        .map(to_attribute_input)
        .collect();

    let result =
        product::replace_attributes(&state.db, shop_id, &input.product_id, attributes).await;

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

    let input = request.into_inner();
    tracing::info!(%shop_id, %merchant_id, product_id = %input.product_id, "替换商品图集");

    let images = input.images.into_iter().map(to_image_input).collect();
    let result = product::replace_images(
        &state.db,
        state.media.as_ref(),
        shop_id,
        &input.product_id,
        images,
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

    let input = request.into_inner();
    tracing::info!(%shop_id, %merchant_id, sku_id = %input.sku_id, "删除 SKU");

    let result = product::delete_sku(&state.db, shop_id, &input.sku_id).await;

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

pub async fn archive_product(
    state: &CatalogState,
    request: Request<ArchiveProductRequest>,
) -> Result<Response<ArchiveProductResponse>, Status> {
    let metadata = request.metadata();
    let shop_id = required_metadata_uuid(metadata, common::metadata::SHOP_ID, "店铺编号")?;
    let merchant_id = required_metadata_uuid(metadata, common::metadata::MERCHANT_ID, "商户编号")?;

    let input = request.into_inner();
    tracing::info!(%shop_id, %merchant_id, product_id = %input.product_id, "归档商品");

    let result = product::archive_product(&state.db, shop_id, &input.product_id).await;

    match result {
        Ok(detail) => Ok(Response::new(ArchiveProductResponse {
            status: Some(ok_status()),
            product: Some(to_product_detail(state.media.as_ref(), detail)),
        })),
        Err(err) => match to_business_status(&err) {
            Some(status) => Ok(Response::new(ArchiveProductResponse {
                status: Some(status),
                ..Default::default()
            })),
            None => Err(to_transport_status(err)),
        },
    }
}

pub async fn restore_product(
    state: &CatalogState,
    request: Request<RestoreProductRequest>,
) -> Result<Response<RestoreProductResponse>, Status> {
    let metadata = request.metadata();
    let shop_id = required_metadata_uuid(metadata, common::metadata::SHOP_ID, "店铺编号")?;
    let merchant_id = required_metadata_uuid(metadata, common::metadata::MERCHANT_ID, "商户编号")?;

    let input = request.into_inner();
    tracing::info!(%shop_id, %merchant_id, product_id = %input.product_id, "恢复商品");

    let result = product::restore_product(&state.db, shop_id, &input.product_id).await;

    match result {
        Ok(detail) => Ok(Response::new(RestoreProductResponse {
            status: Some(ok_status()),
            product: Some(to_product_detail(state.media.as_ref(), detail)),
        })),
        Err(err) => match to_business_status(&err) {
            Some(status) => Ok(Response::new(RestoreProductResponse {
                status: Some(status),
                ..Default::default()
            })),
            None => Err(to_transport_status(err)),
        },
    }
}

pub async fn list_merchant_products(
    state: &CatalogState,
    request: Request<ListMerchantProductsRequest>,
) -> Result<Response<ListMerchantProductsResponse>, Status> {
    let metadata = request.metadata();
    let shop_id = required_metadata_uuid(metadata, common::metadata::SHOP_ID, "店铺编号")?;
    let merchant_id = required_metadata_uuid(metadata, common::metadata::MERCHANT_ID, "商户编号")?;

    let input = request.into_inner();
    tracing::info!(
        %shop_id,
        %merchant_id,
        status = %input.status,
        page = input.page,
        page_size = input.page_size,
        "查询商品列表"
    );

    let result = product::list_products(
        &state.db,
        shop_id,
        ListProductsInput {
            status: non_empty(input.status),
            archived: Some(input.archived),
            keyword: non_empty(input.keyword),
            page: input.page,
            page_size: input.page_size,
        },
    )
    .await;

    match result {
        Ok(list) => Ok(Response::new(ListMerchantProductsResponse {
            status: Some(ok_status()),
            items: list
                .items
                .into_iter()
                .map(|item| MerchantProductListItem {
                    id: item.id.to_string(),
                    name: item.name,
                    subtitle: item.subtitle.unwrap_or_default(),
                    product_status: product_status_label(item.status).to_owned(),
                    archived: item.archived,
                    cover_image_url: item
                        .cover_image_key
                        .map(|key| state.media.public_url(&key))
                        .unwrap_or_default(),
                    min_price_cents: item.min_price_cents,
                    max_price_cents: item.max_price_cents,
                    sku_count: item.sku_count,
                    created_at: item.created_at.to_rfc3339(),
                    updated_at: item.updated_at.to_rfc3339(),
                })
                .collect(),
            total: list.total as i64,
            page: list.page as i32,
            page_size: list.page_size as i32,
        })),
        Err(err) => match to_business_status(&err) {
            Some(status) => Ok(Response::new(ListMerchantProductsResponse {
                status: Some(status),
                ..Default::default()
            })),
            None => Err(to_transport_status(err)),
        },
    }
}

pub async fn get_merchant_product(
    state: &CatalogState,
    request: Request<GetMerchantProductRequest>,
) -> Result<Response<GetMerchantProductResponse>, Status> {
    let metadata = request.metadata();
    let shop_id = required_metadata_uuid(metadata, common::metadata::SHOP_ID, "店铺编号")?;
    let merchant_id = required_metadata_uuid(metadata, common::metadata::MERCHANT_ID, "商户编号")?;

    let input = request.into_inner();
    tracing::info!(%shop_id, %merchant_id, product_id = %input.product_id, "查询商品详情");

    let result = product::get_product(&state.db, shop_id, &input.product_id).await;

    match result {
        Ok(detail) => Ok(Response::new(GetMerchantProductResponse {
            status: Some(ok_status()),
            product: Some(to_product_detail(state.media.as_ref(), detail)),
        })),
        Err(err) => match to_business_status(&err) {
            Some(status) => Ok(Response::new(GetMerchantProductResponse {
                status: Some(status),
                ..Default::default()
            })),
            None => Err(to_transport_status(err)),
        },
    }
}

pub async fn list_operator_products(
    state: &CatalogState,
    request: Request<ListOperatorProductsRequest>,
) -> Result<Response<ListOperatorProductsResponse>, Status> {
    let input = request.into_inner();
    tracing::info!(
        status = %input.status,
        shop_id = %input.shop_id,
        page = input.page,
        page_size = input.page_size,
        "运营查询商品列表"
    );

    let result = product::list_operator_products(
        &state.db,
        ListOperatorProductsInput {
            status: non_empty(input.status),
            shop_id: non_empty(input.shop_id),
            archived: input.archived,
            keyword: non_empty(input.keyword),
            page: input.page,
            page_size: input.page_size,
        },
    )
    .await;

    match result {
        Ok(list) => Ok(Response::new(ListOperatorProductsResponse {
            status: Some(ok_status()),
            items: list
                .items
                .into_iter()
                .map(|item| OperatorProductListItem {
                    id: item.id.to_string(),
                    shop_id: item.shop_id.to_string(),
                    name: item.name,
                    subtitle: item.subtitle.unwrap_or_default(),
                    product_status: product_status_label(item.status).to_owned(),
                    archived: item.archived,
                    forced_off_shelf: item.forced_off_shelf,
                    cover_image_url: item
                        .cover_image_key
                        .map(|key| state.media.public_url(&key))
                        .unwrap_or_default(),
                    min_price_cents: item.min_price_cents,
                    max_price_cents: item.max_price_cents,
                    sku_count: item.sku_count,
                    created_at: item.created_at.to_rfc3339(),
                    updated_at: item.updated_at.to_rfc3339(),
                })
                .collect(),
            total: list.total,
            page: list.page,
            page_size: list.page_size,
        })),
        Err(err) => match to_business_status(&err) {
            Some(status) => Ok(Response::new(ListOperatorProductsResponse {
                status: Some(status),
                ..Default::default()
            })),
            None => Err(to_transport_status(err)),
        },
    }
}

pub async fn get_operator_product(
    state: &CatalogState,
    request: Request<GetOperatorProductRequest>,
) -> Result<Response<GetOperatorProductResponse>, Status> {
    let input = request.into_inner();
    tracing::info!(product_id = %input.product_id, "运营查询商品详情");

    let result = product::get_operator_product(&state.db, &input.product_id).await;

    match result {
        Ok(detail) => Ok(Response::new(GetOperatorProductResponse {
            status: Some(ok_status()),
            product: Some(to_product_detail(state.media.as_ref(), detail)),
        })),
        Err(err) => match to_business_status(&err) {
            Some(status) => Ok(Response::new(GetOperatorProductResponse {
                status: Some(status),
                ..Default::default()
            })),
            None => Err(to_transport_status(err)),
        },
    }
}

pub async fn force_off_shelf_product(
    state: &CatalogState,
    request: Request<ForceOffShelfProductRequest>,
) -> Result<Response<ForceOffShelfProductResponse>, Status> {
    let input = request.into_inner();
    let operator_id = uuid::Uuid::parse_str(&input.operator_id)
        .map_err(|_| Status::invalid_argument("操作者编号格式不正确（operator_id）"))?;
    tracing::info!(
        product_id = %input.product_id,
        %operator_id,
        reason = %input.reason,
        "运营强制下架商品"
    );

    let result =
        product::force_off_shelf_product(&state.db, &input.product_id, operator_id, &input.reason)
            .await;

    match result {
        Ok(detail) => Ok(Response::new(ForceOffShelfProductResponse {
            status: Some(ok_status()),
            product: Some(to_product_detail(state.media.as_ref(), detail)),
        })),
        Err(err) => match to_business_status(&err) {
            Some(status) => Ok(Response::new(ForceOffShelfProductResponse {
                status: Some(status),
                ..Default::default()
            })),
            None => Err(to_transport_status(err)),
        },
    }
}

pub async fn allow_publish_product(
    state: &CatalogState,
    request: Request<AllowPublishProductRequest>,
) -> Result<Response<AllowPublishProductResponse>, Status> {
    let input = request.into_inner();
    let operator_id = uuid::Uuid::parse_str(&input.operator_id)
        .map_err(|_| Status::invalid_argument("操作者编号格式不正确（operator_id）"))?;
    tracing::info!(product_id = %input.product_id, %operator_id, "运营解除强制下架");

    let result = product::allow_publish_product(&state.db, &input.product_id, operator_id).await;

    match result {
        Ok(detail) => Ok(Response::new(AllowPublishProductResponse {
            status: Some(ok_status()),
            product: Some(to_product_detail(state.media.as_ref(), detail)),
        })),
        Err(err) => match to_business_status(&err) {
            Some(status) => Ok(Response::new(AllowPublishProductResponse {
                status: Some(status),
                ..Default::default()
            })),
            None => Err(to_transport_status(err)),
        },
    }
}

pub async fn list_product_moderation_logs(
    state: &CatalogState,
    request: Request<ListProductModerationLogsRequest>,
) -> Result<Response<ListProductModerationLogsResponse>, Status> {
    let input = request.into_inner();

    let result = product::list_moderation_logs(
        &state.db,
        &input.product_id,
        input.page.max(1) as u32,
        input.page_size.max(1) as u32,
    )
    .await;

    match result {
        Ok(page) => Ok(Response::new(ListProductModerationLogsResponse {
            status: Some(ok_status()),
            logs: page
                .items
                .into_iter()
                .map(|log| ProductModerationLogItem {
                    id: log.id.to_string(),
                    product_id: log.product_id.to_string(),
                    shop_id: log.shop_id.to_string(),
                    operator_id: log.operator_id.to_string(),
                    action: log.action,
                    reason: log.reason.unwrap_or_default(),
                    created_at: log.created_at.to_rfc3339(),
                })
                .collect(),
            total: page.total,
            page: page.page,
            page_size: page.page_size,
        })),
        Err(err) => match to_business_status(&err) {
            Some(status) => Ok(Response::new(ListProductModerationLogsResponse {
                status: Some(status),
                ..Default::default()
            })),
            None => Err(to_transport_status(err)),
        },
    }
}

pub async fn publish_product(
    state: &CatalogState,
    request: Request<PublishProductRequest>,
) -> Result<Response<PublishProductResponse>, Status> {
    let metadata = request.metadata();
    let shop_id = required_metadata_uuid(metadata, common::metadata::SHOP_ID, "店铺编号")?;
    let merchant_id = required_metadata_uuid(metadata, common::metadata::MERCHANT_ID, "商户编号")?;

    let input = request.into_inner();
    tracing::info!(%shop_id, %merchant_id, product_id = %input.product_id, "上架商品");

    let result = product::publish_product(&state.db, shop_id, &input.product_id).await;

    match result {
        Ok(product) => Ok(Response::new(PublishProductResponse {
            status: Some(ok_status()),
            id: product.id.to_string(),
            product_status: product_status_label(product.status).to_owned(),
        })),
        Err(err) => match to_business_status(&err) {
            Some(status) => Ok(Response::new(PublishProductResponse {
                status: Some(status),
                ..Default::default()
            })),
            None => Err(to_transport_status(err)),
        },
    }
}

pub async fn off_shelf_product(
    state: &CatalogState,
    request: Request<OffShelfProductRequest>,
) -> Result<Response<OffShelfProductResponse>, Status> {
    let metadata = request.metadata();
    let shop_id = required_metadata_uuid(metadata, common::metadata::SHOP_ID, "店铺编号")?;
    let merchant_id = required_metadata_uuid(metadata, common::metadata::MERCHANT_ID, "商户编号")?;

    let input = request.into_inner();
    tracing::info!(%shop_id, %merchant_id, product_id = %input.product_id, "下架商品");

    let result = product::off_shelf_product(&state.db, shop_id, &input.product_id).await;

    match result {
        Ok(product) => Ok(Response::new(OffShelfProductResponse {
            status: Some(ok_status()),
            id: product.id.to_string(),
            product_status: product_status_label(product.status).to_owned(),
        })),
        Err(err) => match to_business_status(&err) {
            Some(status) => Ok(Response::new(OffShelfProductResponse {
                status: Some(status),
                ..Default::default()
            })),
            None => Err(to_transport_status(err)),
        },
    }
}

pub async fn upload_product_image(
    state: &CatalogState,
    request: Request<UploadProductImageRequest>,
) -> Result<Response<UploadProductImageResponse>, Status> {
    let metadata = request.metadata();
    let shop_id = required_metadata_uuid(metadata, common::metadata::SHOP_ID, "店铺编号")?;
    let merchant_id = required_metadata_uuid(metadata, common::metadata::MERCHANT_ID, "商户编号")?;

    let input = request.into_inner();
    tracing::info!(%shop_id, %merchant_id, "上传商品图片");

    let result = cover::upload_cover(state.media.as_ref(), shop_id, input.image).await;

    match result {
        Ok((key, url)) => Ok(Response::new(UploadProductImageResponse {
            status: Some(ok_status()),
            image_key: key,
            image_url: url,
        })),
        Err(err) => match to_business_status(&err) {
            Some(status) => Ok(Response::new(UploadProductImageResponse {
                status: Some(status),
                ..Default::default()
            })),
            None => Err(to_transport_status(err)),
        },
    }
}

fn to_image_input(image: CreateProductImage) -> CreateProductImageInput {
    CreateProductImageInput {
        image_key: image.image_key,
        sort_order: image.sort_order,
        is_cover: image.is_cover,
    }
}

fn to_sku_input(sku: CreateProductSku) -> CreateProductSkuInput {
    CreateProductSkuInput {
        sku_code: non_empty(sku.sku_code),
        spec_value_ids: sku.spec_value_ids,
        price_cents: sku.price_cents,
        original_price_cents: sku.original_price_cents,
    }
}

fn to_attribute_input(attribute: CreateProductAttribute) -> CreateProductAttributeInput {
    CreateProductAttributeInput {
        attribute_id: attribute.attribute_id,
        option_id: non_empty(attribute.option_id),
        value_text: non_empty(attribute.value_text),
    }
}
