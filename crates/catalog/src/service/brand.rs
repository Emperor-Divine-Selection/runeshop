use std::collections::HashMap;

use sea_orm::{ConnectionTrait, DatabaseConnection, TransactionTrait};
use uuid::Uuid;

use crate::model::brands::Model;
use crate::model::sea_orm_active_enums::BrandStatus;
use crate::service::audit::{self, AuditContext};
use crate::service::error::ServiceError;
use crate::store::brand::{self, NewBrand};
use media::{MediaError, MediaKind, MediaStore};

const MAX_NAME_CHARS: usize = 64;
const MAX_LOGO_KEY_CHARS: usize = 255;
const LOGO_PREFIX: &str = "brands/";

#[derive(Debug)]
pub struct CreateBrandInput {
    pub name: String,
    pub logo_key: Option<String>,
    pub sort_order: i32,
}

#[derive(Debug)]
pub struct UpdateBrandInput {
    pub name: Option<String>,
    /// `None` = 不修改；`Some("")` = 清空 logo
    pub logo_key: Option<String>,
    pub sort_order: Option<i32>,
}

#[derive(Debug)]
pub struct BrandItem {
    pub brand: Model,
    pub product_count: i64,
}

#[derive(Debug)]
pub struct BrandPage {
    pub items: Vec<BrandItem>,
    pub total: u64,
    pub page: u32,
    pub page_size: u32,
}

pub async fn list(
    db: &DatabaseConnection,
    status: Option<String>,
    page: u32,
    page_size: u32,
) -> Result<BrandPage, ServiceError> {
    let status = parse_status(status)?;
    let page = page.max(1);
    let page_size = page_size.clamp(1, 100);

    let (brands, total) = brand::list_page(db, status, page as u64, page_size as u64).await?;
    let ids = brands.iter().map(|item| item.id).collect::<Vec<_>>();
    let counts = brand::count_products_by_brand_ids(db, &ids).await?;
    let count_map = counts
        .into_iter()
        .filter_map(|item| item.brand_id.map(|brand_id| (brand_id, item.product_count)))
        .collect::<HashMap<_, _>>();

    let items = brands
        .into_iter()
        .map(|item| BrandItem {
            product_count: count_map.get(&item.id).copied().unwrap_or(0),
            brand: item,
        })
        .collect();

    Ok(BrandPage {
        items,
        total,
        page,
        page_size,
    })
}

pub async fn create(
    db: &DatabaseConnection,
    input: CreateBrandInput,
    audit_ctx: &AuditContext,
) -> Result<BrandItem, ServiceError> {
    let name = normalize_name(&input.name)?;
    if input.sort_order < 0 {
        return Err(invalid_sort_order());
    }

    let logo_key = validate_logo_key(normalize_optional(input.logo_key))?;
    let txn = db.begin().await?;

    if brand::find_by_name(&txn, &name).await?.is_some() {
        return Err(ServiceError::Conflict("品牌已存在".to_owned()));
    }

    let brand = brand::create(
        &txn,
        NewBrand {
            id: Uuid::now_v7(),
            name: name.clone(),
            logo_key: logo_key.clone(),
            sort_order: input.sort_order,
        },
    )
    .await?;

    let item = get_item(&txn, brand.id).await?;
    audit::record(
        &txn,
        audit_ctx,
        "operator.brand.created",
        "brand",
        brand.id,
        serde_json::json!({
            "name": name,
            "logo_key": logo_key,
            "sort_order": input.sort_order,
        }),
    )
    .await?;

    txn.commit().await?;
    Ok(item)
}

pub async fn update(
    db: &DatabaseConnection,
    raw_id: &str,
    input: UpdateBrandInput,
    audit_ctx: &AuditContext,
) -> Result<BrandItem, ServiceError> {
    let id = parse_uuid(raw_id, "品牌编号")?;
    let txn = db.begin().await?;
    let current = brand::find_by_id(&txn, id)
        .await?
        .ok_or_else(|| ServiceError::StateChanged("品牌不存在".to_owned()))?;

    let name = match input.name {
        Some(raw) => normalize_name(&raw)?,
        None => current.name.clone(),
    };
    let sort_order = input.sort_order.unwrap_or(current.sort_order);
    if sort_order < 0 {
        return Err(invalid_sort_order());
    }

    let logo_key = match input.logo_key {
        Some(raw) => validate_logo_key(normalize_optional(Some(raw)))?,
        None => current.logo_key.clone(),
    };

    if name != current.name {
        if let Some(existing) = brand::find_by_name(&txn, &name).await? {
            if existing.id != id {
                return Err(ServiceError::Conflict("品牌已存在".to_owned()));
            }
        }
    }

    let brand = brand::update_fields(&txn, id, &name, logo_key.clone(), sort_order)
        .await?
        .ok_or_else(|| ServiceError::StateChanged("品牌不存在".to_owned()))?;

    let item = get_item(&txn, brand.id).await?;
    audit::record(
        &txn,
        audit_ctx,
        "operator.brand.updated",
        "brand",
        id,
        serde_json::json!({
            "old_name": current.name,
            "new_name": name,
            "old_logo_key": current.logo_key,
            "new_logo_key": logo_key,
            "old_sort_order": current.sort_order,
            "new_sort_order": sort_order,
        }),
    )
    .await?;

    txn.commit().await?;
    Ok(item)
}

pub async fn set_status(
    db: &DatabaseConnection,
    raw_id: &str,
    raw_status: &str,
    audit_ctx: &AuditContext,
) -> Result<BrandItem, ServiceError> {
    let id = parse_uuid(raw_id, "品牌编号")?;
    let txn = db.begin().await?;
    let current = brand::find_by_id(&txn, id)
        .await?
        .ok_or_else(|| ServiceError::StateChanged("品牌不存在".to_owned()))?;

    let status = match raw_status {
        "active" => BrandStatus::Active,
        "disabled" => BrandStatus::Disabled,
        _ => return Err(ServiceError::InvalidParams("状态值不正确".to_owned())),
    };

    let brand = brand::set_status(&txn, id, status.clone())
        .await?
        .ok_or_else(|| ServiceError::StateChanged("品牌不存在".to_owned()))?;

    let item = get_item(&txn, brand.id).await?;
    let action = if status == BrandStatus::Active {
        "operator.brand.enabled"
    } else {
        "operator.brand.disabled"
    };
    audit::record(
        &txn,
        audit_ctx,
        action,
        "brand",
        id,
        serde_json::json!({
            "name": current.name,
            "old_status": status_text(&current.status),
            "new_status": status_text(&status),
        }),
    )
    .await?;

    txn.commit().await?;
    Ok(item)
}

pub async fn delete(
    db: &DatabaseConnection,
    raw_id: &str,
    audit_ctx: &AuditContext,
) -> Result<(), ServiceError> {
    let id = parse_uuid(raw_id, "品牌编号")?;
    let txn = db.begin().await?;
    let current = brand::find_by_id(&txn, id)
        .await?
        .ok_or_else(|| ServiceError::StateChanged("品牌不存在".to_owned()))?;

    if brand::count_products_for_brand(&txn, id).await? > 0 {
        return Err(ServiceError::StateChanged(
            "品牌下还有商品，不能删除".to_owned(),
        ));
    }

    brand::delete(&txn, id).await?;
    audit::record(
        &txn,
        audit_ctx,
        "operator.brand.deleted",
        "brand",
        id,
        serde_json::json!({
            "name": current.name,
            "logo_key": current.logo_key,
            "sort_order": current.sort_order,
            "status": status_text(&current.status),
        }),
    )
    .await?;

    txn.commit().await?;
    Ok(())
}

pub async fn get_item<C: ConnectionTrait>(db: &C, id: Uuid) -> Result<BrandItem, ServiceError> {
    let brand = brand::find_by_id(db, id)
        .await?
        .ok_or_else(|| ServiceError::StateChanged("品牌不存在".to_owned()))?;
    let product_count = brand::count_products_for_brand(db, id).await? as i64;

    Ok(BrandItem {
        brand,
        product_count,
    })
}

pub async fn upload_logo(
    media: &MediaStore,
    bytes: Vec<u8>,
) -> Result<(String, String), ServiceError> {
    let key = media
        .upload_image(MediaKind::brand_logo(), bytes)
        .await
        .map_err(to_service_error)?;

    let url = media.public_url(&key);
    Ok((key, url))
}

fn normalize_name(raw: &str) -> Result<String, ServiceError> {
    let name = raw.trim();
    if name.is_empty() {
        return Err(ServiceError::InvalidParams("品牌名不能为空".to_owned()));
    }
    if name.chars().count() > MAX_NAME_CHARS {
        return Err(ServiceError::InvalidParams(format!(
            "品牌名不能超过 {MAX_NAME_CHARS} 个字符"
        )));
    }
    Ok(name.to_owned())
}

fn validate_logo_key(raw: Option<String>) -> Result<Option<String>, ServiceError> {
    let Some(key) = raw else {
        return Ok(None);
    };
    if !key.starts_with(LOGO_PREFIX) {
        return Err(ServiceError::InvalidParams(
            "品牌 logo 不属于媒体仓库".to_owned(),
        ));
    }
    if key.chars().count() > MAX_LOGO_KEY_CHARS {
        return Err(ServiceError::InvalidParams(format!(
            "品牌 logo 地址不能超过 {MAX_LOGO_KEY_CHARS} 个字符"
        )));
    }
    Ok(Some(key))
}

fn parse_status(raw: Option<String>) -> Result<Option<BrandStatus>, ServiceError> {
    let Some(raw) = normalize_optional(raw) else {
        return Ok(None);
    };

    match raw.as_str() {
        "active" => Ok(Some(BrandStatus::Active)),
        "disabled" => Ok(Some(BrandStatus::Disabled)),
        _ => Err(ServiceError::InvalidParams("状态值不正确".to_owned())),
    }
}

fn parse_uuid(raw: &str, label: &str) -> Result<Uuid, ServiceError> {
    Uuid::parse_str(raw.trim())
        .map_err(|_| ServiceError::InvalidParams(format!("{label}格式不正确")))
}

fn invalid_sort_order() -> ServiceError {
    ServiceError::InvalidParams("排序值不能为负".to_owned())
}

fn status_text(status: &BrandStatus) -> &'static str {
    match status {
        BrandStatus::Active => "active",
        BrandStatus::Disabled => "disabled",
    }
}

fn normalize_optional(raw: Option<String>) -> Option<String> {
    raw.map(|value| value.trim().to_owned())
        .filter(|value| !value.is_empty())
}

fn to_service_error(err: MediaError) -> ServiceError {
    match &err {
        MediaError::TooLarge { .. } | MediaError::InvalidImage(_) => {
            ServiceError::InvalidParams(err.user_message())
        }
        MediaError::Config(_) | MediaError::Storage(_) => {
            tracing::error!(error = %err, "保存品牌 logo 失败");
            ServiceError::Internal("品牌 logo 保存失败".to_owned())
        }
    }
}
