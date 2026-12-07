use sea_orm::ConnectionTrait;
use sea_orm::entity::prelude::DateTimeWithTimeZone;
use uuid::Uuid;

use crate::model::merchant_applications::Model;
use crate::model::sea_orm_active_enums::ApplicationStatus;
use crate::service::error::ServiceError;
use crate::service::normalize::normalize_keyword;
use crate::store::merchant;
use crate::store::merchant_application;

#[derive(Debug)]
pub struct ApplicationPage {
    pub items: Vec<Model>,
    pub total: u64,
    pub page: u32,
    pub page_size: u32,
}

/// 运营看待审列表。`status = None` 表示全部。
pub async fn list<C: ConnectionTrait>(
    db: &C,
    status: Option<ApplicationStatus>,
    keyword: Option<String>,
    page: u32,
    page_size: u32,
) -> Result<ApplicationPage, ServiceError> {
    // 参数夹取：翻页从 1 开始，每页最多 100（§19：分页上限是业务规则）
    let page = page.max(1);
    let page_size = page_size.clamp(1, 100);

    let (items, total) = merchant_application::list_page(
        db,
        status,
        normalize_keyword(keyword),
        page as u64,
        page_size as u64,
    )
    .await?;

    Ok(ApplicationPage {
        items,
        total,
        page,
        page_size,
    })
}

/// 运营看单个申请；不存在返回 1006（刷新列表）。
pub async fn get<C: ConnectionTrait>(db: &C, application_id: Uuid) -> Result<Model, ServiceError> {
    merchant_application::find_by_id(db, application_id)
        .await?
        .ok_or_else(|| ServiceError::StateChanged("申请记录不存在".to_owned()))
}
#[derive(Debug)]
pub struct UnactivatedMerchant {
    pub id: Uuid,
    pub shop_name: String,
    pub username: String,
    pub email: String,
    pub created_at: DateTimeWithTimeZone,
}

#[derive(Debug)]
pub struct UnactivatedPage {
    pub items: Vec<UnactivatedMerchant>,
    pub total: u64,
    pub page: u32,
    pub page_size: u32,
}

/// 已通过审批、但还没设密码的 active 商户。
pub async fn list_unactivated_merchants<C: ConnectionTrait>(
    db: &C,
    page: u32,
    page_size: u32,
) -> Result<UnactivatedPage, ServiceError> {
    let page = page.max(1);
    let page_size = page_size.clamp(1, 100);

    let (rows, total) = merchant::list_unactivated_page(db, page as u64, page_size as u64).await?;

    let items = rows
        .into_iter()
        .map(|(merchant, shop)| {
            let shop_name = match shop {
                Some(shop) => shop.name,
                None => {
                    tracing::error!(
                        merchant_id = %merchant.id,
                        shop_id = %merchant.shop_id,
                        "商户的店铺不存在"
                    );
                    String::new()
                }
            };

            UnactivatedMerchant {
                id: merchant.id,
                shop_name,
                username: merchant.username,
                email: merchant.email,
                created_at: merchant.created_at,
            }
        })
        .collect();

    Ok(UnactivatedPage {
        items,
        total,
        page,
        page_size,
    })
}
