use tonic::{Request, Response, Status};

use super::mapping::to_product_detail;
use crate::grpc::common::{
    non_empty, ok_status, product_status_label, required_metadata_uuid, to_business_status,
    to_transport_status,
};
use crate::grpc::{
    GetMerchantProductRequest, GetMerchantProductResponse, GetOperatorProductRequest,
    GetOperatorProductResponse, ListMerchantProductsRequest, ListMerchantProductsResponse,
    ListOperatorProductsRequest, ListOperatorProductsResponse, MerchantProductListItem,
    OperatorProductListItem,
};
use crate::service::product::{self, ListOperatorProductsInput, ListProductsInput};
use crate::state::CatalogState;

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
