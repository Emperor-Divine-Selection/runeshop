use std::collections::HashSet;

use sea_orm::ConnectionTrait;
use uuid::Uuid;

use crate::model::products::Model;
use crate::model::sea_orm_active_enums::BrandStatus;
use crate::service::category as category_rules;
use crate::service::error::ServiceError;
use crate::store::{
    attribute, brand, category, product_attribute_value, product_image, product_sku,
};

use super::support::{normalize_optional, parse_uuid};

pub(super) async fn validate_publishable<C: ConnectionTrait>(
    db: &C,
    product: &Model,
) -> Result<(), ServiceError> {
    let categories = category::find_all(db).await?;
    let category = categories
        .iter()
        .find(|item| item.id == product.category_id)
        .ok_or_else(|| ServiceError::InvalidParams("类目不存在".to_owned()))?;
    if !category_rules::effective_active(&categories, category.id) {
        return Err(ServiceError::InvalidParams("类目已停用".to_owned()));
    }

    if let Some(brand_id) = product.brand_id {
        let brand = brand::find_by_id(db, brand_id)
            .await?
            .ok_or_else(|| ServiceError::InvalidParams("品牌不存在".to_owned()))?;
        if brand.status != BrandStatus::Active {
            return Err(ServiceError::InvalidParams("品牌已停用".to_owned()));
        }
    }

    let images = product_image::find_by_product(db, product.id).await?;
    if images.is_empty() {
        return Err(ServiceError::InvalidParams("至少需要一张图片".to_owned()));
    }
    if images.iter().filter(|image| image.is_cover).count() != 1 {
        return Err(ServiceError::InvalidParams("必须恰好一张封面".to_owned()));
    }

    let sku_count = product_sku::count_by_product(db, product.id).await?;
    if sku_count == 0 {
        return Err(ServiceError::InvalidParams("至少需要一个 SKU".to_owned()));
    }

    let definitions = attribute::find_definitions_by_category(db, product.category_id).await?;
    let values = product_attribute_value::find_by_product(db, product.id).await?;
    let submitted = values
        .iter()
        .map(|value| value.attribute_id)
        .collect::<HashSet<_>>();
    for definition in definitions
        .iter()
        .filter(|definition| definition.is_required)
    {
        if !submitted.contains(&definition.id) {
            return Err(ServiceError::InvalidParams(format!(
                "缺少必填参数：{}",
                definition.name
            )));
        }
    }

    Ok(())
}

pub(super) async fn validate_category<C: ConnectionTrait>(
    db: &C,
    raw: &str,
) -> Result<Uuid, ServiceError> {
    let category_id = parse_uuid(raw, "类目编号")?;
    let categories = category::find_all(db).await?;
    let category = categories
        .iter()
        .find(|item| item.id == category_id)
        .ok_or_else(|| ServiceError::InvalidParams("类目不存在".to_owned()))?;

    if !category_rules::effective_active(&categories, category.id) {
        return Err(ServiceError::InvalidParams("类目已停用".to_owned()));
    }
    if categories
        .iter()
        .any(|item| item.parent_id == Some(category_id))
    {
        return Err(ServiceError::InvalidParams(
            "商品只能挂在叶子类目".to_owned(),
        ));
    }
    Ok(category_id)
}

pub(super) async fn validate_brand<C: ConnectionTrait>(
    db: &C,
    raw: Option<String>,
) -> Result<Option<Uuid>, ServiceError> {
    let Some(raw) = normalize_optional(raw) else {
        return Ok(None);
    };

    let brand_id = parse_uuid(&raw, "品牌编号")?;
    let brand = brand::find_by_id(db, brand_id)
        .await?
        .ok_or_else(|| ServiceError::InvalidParams("品牌不存在".to_owned()))?;
    if brand.status != BrandStatus::Active {
        return Err(ServiceError::InvalidParams("品牌已停用".to_owned()));
    }
    Ok(Some(brand_id))
}
