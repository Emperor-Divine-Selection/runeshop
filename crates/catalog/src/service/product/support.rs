use uuid::Uuid;

use crate::model::products::Model;
use crate::model::sea_orm_active_enums::ProductStatus;
use crate::service::error::ServiceError;

use super::{MAX_NAME_CHARS, MAX_SUBTITLE_CHARS};

pub(super) fn parse_uuid(raw: &str, label: &str) -> Result<Uuid, ServiceError> {
    Uuid::parse_str(raw.trim())
        .map_err(|_| ServiceError::InvalidParams(format!("{label}格式不正确")))
}

pub(super) fn make_signature(value_ids: &[Uuid]) -> String {
    let mut ids = value_ids.to_vec();
    ids.sort();
    ids.iter()
        .map(|id| id.to_string())
        .collect::<Vec<_>>()
        .join(",")
}

pub(super) fn parse_number(value: &str) -> Result<(), ServiceError> {
    let parsed: f64 = value
        .parse()
        .map_err(|_| ServiceError::InvalidParams("number 参数必须是数字".to_owned()))?;
    if !parsed.is_finite() {
        return Err(ServiceError::InvalidParams(
            "number 参数必须是有限数字".to_owned(),
        ));
    }
    Ok(())
}

pub(super) fn ensure_not_archived(product: &Model) -> Result<(), ServiceError> {
    if product.archived_at.is_some() {
        return Err(ServiceError::StateChanged(
            "商品已归档，请先恢复".to_owned(),
        ));
    }
    Ok(())
}

pub(super) fn ensure_not_forced_off_shelf(product: &Model) -> Result<(), ServiceError> {
    if product.forced_off_shelf_at.is_some() {
        return Err(ServiceError::StateChanged(
            "商品已被运营强制下架，请等待处理".to_owned(),
        ));
    }
    Ok(())
}

pub(super) fn normalize_name(raw: &str) -> Result<String, ServiceError> {
    let name = raw.trim();
    if name.is_empty() {
        return Err(ServiceError::InvalidParams("商品名不能为空".to_owned()));
    }
    if name.chars().count() > MAX_NAME_CHARS {
        return Err(ServiceError::InvalidParams(format!(
            "商品名不能超过 {MAX_NAME_CHARS} 个字符"
        )));
    }
    Ok(name.to_owned())
}

pub(super) fn normalize_subtitle(raw: Option<String>) -> Result<Option<String>, ServiceError> {
    let Some(subtitle) = normalize_optional(raw) else {
        return Ok(None);
    };
    if subtitle.chars().count() > MAX_SUBTITLE_CHARS {
        return Err(ServiceError::InvalidParams(format!(
            "副标题不能超过 {MAX_SUBTITLE_CHARS} 个字符"
        )));
    }
    Ok(Some(subtitle))
}

pub(super) fn normalize_optional(raw: Option<String>) -> Option<String> {
    raw.map(|value| value.trim().to_owned())
        .filter(|value| !value.is_empty())
}

pub(super) fn parse_product_status(
    raw: Option<String>,
) -> Result<Option<ProductStatus>, ServiceError> {
    let Some(raw) = normalize_optional(raw) else {
        return Ok(None);
    };

    match raw.as_str() {
        "draft" => Ok(Some(ProductStatus::Draft)),
        "on_sale" => Ok(Some(ProductStatus::OnSale)),
        "off_shelf" => Ok(Some(ProductStatus::OffShelf)),
        _ => Err(ServiceError::InvalidParams("状态值不正确".to_owned())),
    }
}

pub(super) fn normalize_page_size(page_size: i32) -> u64 {
    if page_size <= 0 {
        return 20;
    }
    page_size.min(100) as u64
}
