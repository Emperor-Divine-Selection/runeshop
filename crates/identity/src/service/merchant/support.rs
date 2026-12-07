use sea_orm::ConnectionTrait;
use uuid::Uuid;

use crate::model::sea_orm_active_enums::ShopStatus;
use crate::service::error::ServiceError;
use crate::store::shop;

/// 店铺冻结 = 整店停业；商户登录 / 取资料 / 权限接口都走这里。
pub(super) async fn ensure_shop_active<C: ConnectionTrait>(
    db: &C,
    shop_id: Uuid,
) -> Result<(), ServiceError> {
    let Some(shop) = shop::find_by_id(db, shop_id).await? else {
        return Err(ServiceError::Internal("商户的店铺不存在".to_owned()));
    };

    if shop.status != ShopStatus::Active {
        return Err(ServiceError::Unauthorized("店铺已被冻结".to_owned()));
    }

    Ok(())
}
