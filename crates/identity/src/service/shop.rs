use sea_orm::ConnectionTrait;
use uuid::Uuid;

use crate::model::merchants::Model as MerchantModel;
use crate::model::sea_orm_active_enums::ShopStatus;
use crate::model::shops::Model;
use crate::service::error::ServiceError;
use crate::store::{merchant, merchant_role, shop};

#[derive(Debug)]
pub struct ShopPage {
    pub items: Vec<Model>,
    pub total: u64,
    pub page: u32,
    pub page_size: u32,
}

/// 运营看店铺列表；`status = None` 表示全部。
pub async fn list<C: ConnectionTrait>(
    db: &C,
    status: Option<ShopStatus>,
    page: u32,
    page_size: u32,
) -> Result<ShopPage, ServiceError> {
    // 和入驻申请列表同一套夹取规则
    let page = page.max(1);
    let page_size = page_size.clamp(1, 100);

    let (items, total) = shop::list_page(db, status, page as u64, page_size as u64).await?;

    Ok(ShopPage {
        items,
        total,
        page,
        page_size,
    })
}

#[derive(Debug)]
pub struct ShopDetail {
    pub shop: Model,
    pub owner: Option<MerchantModel>,
    pub merchant_count: u64,
}

/// 店铺详情：店主账号 + 商户数量。
pub async fn get<C: ConnectionTrait>(db: &C, shop_id: Uuid) -> Result<ShopDetail, ServiceError> {
    let shop = shop::find_by_id(db, shop_id)
        .await?
        .ok_or_else(|| ServiceError::StateChanged("店铺不存在".to_owned()))?;

    let Some(owner_role) = merchant_role::find_by_permission(db, "owner").await? else {
        return Err(ServiceError::Internal("缺少 owner 角色".to_owned()));
    };

    let owner = merchant::find_by_shop_and_role(db, shop_id, owner_role.id).await?;
    let merchant_count = merchant::count_by_shop(db, shop_id).await?;

    Ok(ShopDetail {
        shop,
        owner,
        merchant_count,
    })
}

pub async fn freeze<C: ConnectionTrait>(db: &C, shop_id: Uuid) -> Result<Model, ServiceError> {
    set_status(db, shop_id, ShopStatus::Frozen).await
}

pub async fn unfreeze<C: ConnectionTrait>(db: &C, shop_id: Uuid) -> Result<Model, ServiceError> {
    set_status(db, shop_id, ShopStatus::Active).await
}

async fn set_status<C: ConnectionTrait>(
    db: &C,
    shop_id: Uuid,
    status: ShopStatus,
) -> Result<Model, ServiceError> {
    shop::update_status(db, shop_id, status)
        .await?
        .ok_or_else(|| ServiceError::StateChanged("店铺不存在".to_owned()))
}
