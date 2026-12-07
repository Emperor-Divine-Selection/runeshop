use axum::{
    Extension,
    extract::{Path, Query, State},
};
use common::response::Meta;

use crate::{
    grpc::BusinessStatus,
    grpc::catalog::{GetMerchantProductRequest, ListMerchantProductsRequest},
    middleware::CurrentUser,
    state::GatewayState,
    transport::error::ApiError,
    transport::response::Envelope,
};

use super::super::common::{attach_merchant_metadata, fetch_shop_id};
use super::mapping::product_detail_response;
use super::types::{ListProductsQuery, ProductDetailReply, ProductListItemReply, ProductListReply};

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
