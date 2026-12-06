use tonic::metadata::MetadataValue;

use crate::{
    grpc::{BusinessStatus, GetMerchantRequest},
    middleware::CurrentUser,
    state::GatewayState,
    transport::error::ApiError,
};

/// 用 token 里的商户 id 查身份服务，拿店铺 id。
///
/// 店铺 id 只从 token 推导，不从请求体 / 查询参数读（§9.1）。
pub(super) async fn fetch_shop_id(
    state: &GatewayState,
    current: &CurrentUser,
) -> Result<Result<String, BusinessStatus>, ApiError> {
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
        return Ok(Err(BusinessStatus {
            code: status.code,
            message: status.message,
        }));
    }

    Ok(Ok(merchant.shop_id))
}

pub(super) fn attach_merchant_metadata<T>(
    request: &mut tonic::Request<T>,
    shop_id: &str,
    merchant_id: &str,
) -> Result<(), ApiError> {
    let shop_id = MetadataValue::try_from(shop_id)
        .map_err(|_| ApiError::internal("店铺编号无法写入 gRPC metadata"))?;
    request
        .metadata_mut()
        .insert(common::metadata::SHOP_ID, shop_id);

    let merchant_id = MetadataValue::try_from(merchant_id)
        .map_err(|_| ApiError::internal("商户编号无法写入 gRPC metadata"))?;
    request
        .metadata_mut()
        .insert(common::metadata::MERCHANT_ID, merchant_id);

    Ok(())
}
