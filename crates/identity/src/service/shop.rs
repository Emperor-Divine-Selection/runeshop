use sea_orm::ConnectionTrait;

use crate::model::sea_orm_active_enums::ShopStatus;
use crate::model::shops::Model;
use crate::service::error::ServiceError;
use crate::store::shop;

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
