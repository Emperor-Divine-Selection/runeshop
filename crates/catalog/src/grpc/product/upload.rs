use tonic::{Request, Response, Status};

use crate::grpc::common::{
    ok_status, required_metadata_uuid, to_business_status, to_transport_status,
};
use crate::grpc::{UploadProductImageRequest, UploadProductImageResponse};
use crate::service::cover;
use crate::state::CatalogState;

pub async fn upload_product_image(
    state: &CatalogState,
    request: Request<UploadProductImageRequest>,
) -> Result<Response<UploadProductImageResponse>, Status> {
    let metadata = request.metadata();
    let shop_id = required_metadata_uuid(metadata, common::metadata::SHOP_ID, "店铺编号")?;
    let merchant_id = required_metadata_uuid(metadata, common::metadata::MERCHANT_ID, "商户编号")?;

    let input = request.into_inner();
    tracing::info!(%shop_id, %merchant_id, "上传商品图片");

    let result = cover::upload_product_image(
        &state.db,
        state.media.as_ref(),
        shop_id,
        merchant_id,
        input.image,
    )
    .await;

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
