use tonic::{Request, Response, Status};

use super::mapping::to_product_detail;
use crate::grpc::common::{
    audit_context, ok_status, product_status_label, required_metadata_uuid, to_business_status,
    to_transport_status,
};
use crate::grpc::{
    ArchiveProductRequest, ArchiveProductResponse, OffShelfProductRequest, OffShelfProductResponse,
    PublishProductRequest, PublishProductResponse, RestoreProductRequest, RestoreProductResponse,
};
use crate::service::product;
use crate::state::CatalogState;

pub async fn archive_product(
    state: &CatalogState,
    request: Request<ArchiveProductRequest>,
) -> Result<Response<ArchiveProductResponse>, Status> {
    let metadata = request.metadata();
    let shop_id = required_metadata_uuid(metadata, common::metadata::SHOP_ID, "店铺编号")?;
    let merchant_id = required_metadata_uuid(metadata, common::metadata::MERCHANT_ID, "商户编号")?;
    let audit_ctx = audit_context(metadata)?;

    let input = request.into_inner();
    tracing::info!(%shop_id, %merchant_id, product_id = %input.product_id, "归档商品");

    let result = product::archive_product(&state.db, shop_id, &input.product_id, &audit_ctx).await;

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
    let audit_ctx = audit_context(metadata)?;

    let input = request.into_inner();
    tracing::info!(%shop_id, %merchant_id, product_id = %input.product_id, "恢复商品");

    let result = product::restore_product(&state.db, shop_id, &input.product_id, &audit_ctx).await;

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

pub async fn publish_product(
    state: &CatalogState,
    request: Request<PublishProductRequest>,
) -> Result<Response<PublishProductResponse>, Status> {
    let metadata = request.metadata();
    let shop_id = required_metadata_uuid(metadata, common::metadata::SHOP_ID, "店铺编号")?;
    let merchant_id = required_metadata_uuid(metadata, common::metadata::MERCHANT_ID, "商户编号")?;
    let audit_ctx = audit_context(metadata)?;

    let input = request.into_inner();
    tracing::info!(%shop_id, %merchant_id, product_id = %input.product_id, "上架商品");

    let result = product::publish_product(&state.db, shop_id, &input.product_id, &audit_ctx).await;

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
    let audit_ctx = audit_context(metadata)?;

    let input = request.into_inner();
    tracing::info!(%shop_id, %merchant_id, product_id = %input.product_id, "下架商品");

    let result =
        product::off_shelf_product(&state.db, shop_id, &input.product_id, &audit_ctx).await;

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
