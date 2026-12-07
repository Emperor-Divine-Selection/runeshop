use media::{MediaError, MediaKind, MediaStore};
use sea_orm::{ConnectionTrait, DatabaseConnection, TransactionTrait};
use uuid::Uuid;

use crate::model::merchants::Model as MerchantModel;
use crate::model::sea_orm_active_enums::{PermissionScope, ShopStatus};
use crate::model::shops::Model;
use crate::service::error::ServiceError;
use crate::service::normalize::normalize_keyword;
use crate::service::role::{AuditContext, write_audit};
use crate::store::outbox::NewEvent;
use crate::store::{merchant, merchant_role, outbox, shop};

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
    keyword: Option<String>,
    page: u32,
    page_size: u32,
) -> Result<ShopPage, ServiceError> {
    // 和入驻申请列表同一套夹取规则
    let page = page.max(1);
    let page_size = page_size.clamp(1, 100);
    let keyword = normalize_keyword(keyword);

    let (items, total) =
        shop::list_page(db, status, keyword, page as u64, page_size as u64).await?;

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

    let Some(owner_role) = merchant_role::find_builtin_by_code(db, "owner").await? else {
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

pub async fn get_many<C: ConnectionTrait>(
    db: &C,
    shop_ids: &[Uuid],
) -> Result<Vec<Model>, ServiceError> {
    Ok(shop::find_by_ids(db, shop_ids).await?)
}

/// 商家端店铺资料：简介和 logo。
pub async fn get_merchant_shop<C: ConnectionTrait>(
    db: &C,
    shop_id: Uuid,
) -> Result<Model, ServiceError> {
    shop::find_by_id(db, shop_id)
        .await?
        .ok_or_else(|| ServiceError::StateChanged("店铺不存在".to_owned()))
}

/// 空串 = 清空简介；`None` = 不修改。
pub async fn update_description(
    db: &DatabaseConnection,
    shop_id: Uuid,
    description: Option<String>,
) -> Result<Model, ServiceError> {
    let Some(raw) = description else {
        return get_merchant_shop(db, shop_id).await;
    };

    let description = normalize_description(&raw)?;
    shop::update_description(db, shop_id, description)
        .await?
        .ok_or_else(|| ServiceError::StateChanged("店铺不存在".to_owned()))
}

/// 上传顺序：先传新图 → 再写 DB → 成功后才删旧图（§11.6）。
pub async fn upload_logo(
    db: &DatabaseConnection,
    media: &MediaStore,
    shop_id: Uuid,
    bytes: Vec<u8>,
) -> Result<String, ServiceError> {
    let shop = get_merchant_shop(db, shop_id).await?;
    let old_key = shop.logo_key;

    let new_key = media
        .upload_image(MediaKind::shop_logo(shop_id), bytes)
        .await
        .map_err(to_media_error)?;

    let saved = shop::update_logo_key(db, shop_id, Some(new_key.clone())).await?;
    if !saved {
        cleanup_new(media, &new_key).await;
        return Err(ServiceError::StateChanged("店铺不存在".to_owned()));
    }

    cleanup_old(media, old_key, &new_key).await;
    Ok(new_key)
}

/// 拼店铺 logo 地址；未设置时返回空串。
pub fn logo_url(media: &MediaStore, logo_key: Option<&str>) -> String {
    logo_key
        .map(|key| media.public_url(key))
        .unwrap_or_default()
}

pub async fn freeze(
    db: &DatabaseConnection,
    shop_id: Uuid,
    audit_ctx: &AuditContext,
) -> Result<Model, ServiceError> {
    set_status(db, shop_id, ShopStatus::Frozen, "shop.frozen", audit_ctx).await
}

pub async fn unfreeze(
    db: &DatabaseConnection,
    shop_id: Uuid,
    audit_ctx: &AuditContext,
) -> Result<Model, ServiceError> {
    set_status(db, shop_id, ShopStatus::Active, "shop.unfrozen", audit_ctx).await
}

async fn set_status(
    db: &DatabaseConnection,
    shop_id: Uuid,
    status: ShopStatus,
    event_type: &str,
    audit_ctx: &AuditContext,
) -> Result<Model, ServiceError> {
    let status_label = status_label(&status);
    let txn = db.begin().await?;

    let shop = shop::update_status(&txn, shop_id, status.clone())
        .await?
        .ok_or_else(|| ServiceError::StateChanged("店铺不存在".to_owned()))?;

    outbox::create(
        &txn,
        NewEvent {
            event_id: Uuid::now_v7(),
            event_type: event_type.to_owned(),
            aggregate_id: shop_id,
            payload: serde_json::json!({
                "shop_id": shop_id,
                "status": status_label,
            }),
        },
    )
    .await?;

    let audit_action = if status == ShopStatus::Frozen {
        "operator.shop.frozen"
    } else {
        "operator.shop.unfrozen"
    };
    write_audit(
        &txn,
        audit_ctx,
        PermissionScope::Operator,
        Some(shop_id),
        audit_action,
        "shop",
        shop_id,
        serde_json::json!({
            "name": shop.name,
            "status": status_label,
        }),
    )
    .await?;

    txn.commit().await?;
    Ok(shop)
}

fn status_label(status: &ShopStatus) -> &'static str {
    match status {
        ShopStatus::Active => "active",
        ShopStatus::Frozen => "frozen",
    }
}

const MAX_DESCRIPTION_CHARS: usize = 500;

fn normalize_description(raw: &str) -> Result<Option<String>, ServiceError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Ok(None);
    }

    if trimmed.chars().count() > MAX_DESCRIPTION_CHARS {
        return Err(ServiceError::InvalidParams(format!(
            "店铺简介不能超过 {MAX_DESCRIPTION_CHARS} 个字符"
        )));
    }

    Ok(Some(trimmed.to_owned()))
}

async fn cleanup_new(media: &MediaStore, key: &str) {
    if let Err(err) = media.delete(key).await {
        tracing::error!(error = %err, key = %key, "保存店铺 logo 失败后，清理新图片也失败");
    }
}

async fn cleanup_old(media: &MediaStore, old_key: Option<String>, new_key: &str) {
    let Some(old_key) = old_key else {
        return;
    };
    if old_key == new_key {
        return;
    }
    if let Err(err) = media.delete(&old_key).await {
        tracing::warn!(error = %err, key = %old_key, "删除旧店铺 logo 失败");
    }
}

fn to_media_error(err: MediaError) -> ServiceError {
    match &err {
        MediaError::TooLarge { .. } | MediaError::InvalidImage(_) => {
            ServiceError::InvalidParams(err.user_message())
        }
        MediaError::Config(_) | MediaError::Storage(_) => {
            tracing::error!(error = %err, "保存店铺 logo 失败");
            ServiceError::Internal("店铺 logo 保存失败".to_owned())
        }
    }
}
