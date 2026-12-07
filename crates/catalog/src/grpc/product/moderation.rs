use tonic::{Request, Response, Status};

use super::mapping::to_product_detail;
use crate::grpc::common::{ok_status, to_business_status, to_transport_status};
use crate::grpc::{
    AllowPublishProductRequest, AllowPublishProductResponse, ForceOffShelfProductRequest,
    ForceOffShelfProductResponse, ListProductModerationLogsRequest,
    ListProductModerationLogsResponse, ProductModerationLogItem,
};
use crate::service::product;
use crate::state::CatalogState;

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
