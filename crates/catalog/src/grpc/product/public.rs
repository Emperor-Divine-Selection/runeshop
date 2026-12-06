use tonic::{Request, Response, Status};

use super::mapping::to_public_product_detail;
use crate::grpc::common::{non_empty, ok_status, to_business_status, to_transport_status};
use crate::grpc::{
    GetPublicProductRequest, GetPublicProductResponse, ListPublicProductsRequest,
    ListPublicProductsResponse, PublicProductListItem,
};
use crate::service::product::{self, ListPublicProductsInput};
use crate::state::CatalogState;

pub(crate) async fn list_public_products(
    state: &CatalogState,
    request: Request<ListPublicProductsRequest>,
) -> Result<Response<ListPublicProductsResponse>, Status> {
    let input = request.into_inner();
    tracing::info!(
        category_id = %input.category_id,
        page = input.page,
        page_size = input.page_size,
        "查询公开商品列表"
    );

    let result = product::list_public_products(
        &state.db,
        ListPublicProductsInput {
            category_id: non_empty(input.category_id),
            page: input.page,
            page_size: input.page_size,
        },
    )
    .await;

    match result {
        Ok(list) => Ok(Response::new(ListPublicProductsResponse {
            status: Some(ok_status()),
            items: list
                .items
                .into_iter()
                .map(|item| PublicProductListItem {
                    id: item.id.to_string(),
                    name: item.name,
                    subtitle: item.subtitle.unwrap_or_default(),
                    cover_image_url: item
                        .cover_image_key
                        .map(|key| state.media.public_url(&key))
                        .unwrap_or_default(),
                    min_price_cents: item.min_price_cents,
                    max_price_cents: item.max_price_cents,
                })
                .collect(),
            total: list.total as i64,
            page: list.page as i32,
            page_size: list.page_size as i32,
        })),
        Err(err) => match to_business_status(&err) {
            Some(status) => Ok(Response::new(ListPublicProductsResponse {
                status: Some(status),
                ..Default::default()
            })),
            None => Err(to_transport_status(err)),
        },
    }
}

pub(crate) async fn get_public_product(
    state: &CatalogState,
    request: Request<GetPublicProductRequest>,
) -> Result<Response<GetPublicProductResponse>, Status> {
    let input = request.into_inner();
    tracing::info!(product_id = %input.product_id, "查询公开商品详情");

    let result = product::get_public_product(&state.db, &input.product_id).await;

    match result {
        Ok(detail) => Ok(Response::new(GetPublicProductResponse {
            status: Some(ok_status()),
            product: Some(to_public_product_detail(state.media.as_ref(), detail)),
        })),
        Err(err) => match to_business_status(&err) {
            Some(status) => Ok(Response::new(GetPublicProductResponse {
                status: Some(status),
                ..Default::default()
            })),
            None => Err(to_transport_status(err)),
        },
    }
}
