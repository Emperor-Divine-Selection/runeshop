use axum::{Extension, extract::State};
use tonic::metadata::MetadataValue;

use crate::{
    grpc::catalog::UploadProductImageRequest,
    grpc::{BusinessStatus, GetMerchantRequest},
    middleware::CurrentUser,
    state::GatewayState,
    transport::error::ApiError,
    transport::extract::ApiBytes,
    transport::response::Envelope,
};

use super::types::ProductImageReply;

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
