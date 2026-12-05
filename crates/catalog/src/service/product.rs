use sea_orm::ConnectionTrait;
use uuid::Uuid;

use crate::model::products::Model;
use crate::model::sea_orm_active_enums::{BrandStatus, CategoryStatus, ProductStatus};
use crate::service::error::ServiceError;
use crate::store::product::{self, NewProduct};
use crate::store::{brand, category};

const MAX_NAME_CHARS: usize = 255;
const MAX_SUBTITLE_CHARS: usize = 255;

#[derive(Debug)]
pub struct CreateProductInput {
    pub category_id: String,
    pub brand_id: Option<String>,
    pub name: String,
    pub subtitle: Option<String>,
    pub description: Option<String>,
}

/// 创建商品：校验类目 / 品牌 / 文本 → 生成 UUID → 写库。
pub async fn create_product<C: ConnectionTrait>(
    db: &C,
    shop_id: Uuid,
    input: CreateProductInput,
) -> Result<Model, ServiceError> {
    let category_id = parse_uuid(&input.category_id, "类目编号")?;
    let category = category::find_by_id(db, category_id)
        .await?
        .ok_or_else(|| ServiceError::InvalidParams("类目不存在".to_owned()))?;
    if category.status != CategoryStatus::Active {
        return Err(ServiceError::InvalidParams("类目已停用".to_owned()));
    }
    if category::has_children(db, category_id).await? {
        return Err(ServiceError::InvalidParams(
            "商品只能挂在叶子类目".to_owned(),
        ));
    }

    let brand_id = match normalize_optional(input.brand_id) {
        Some(raw) => {
            let brand_id = parse_uuid(&raw, "品牌编号")?;
            let brand = brand::find_by_id(db, brand_id)
                .await?
                .ok_or_else(|| ServiceError::InvalidParams("品牌不存在".to_owned()))?;
            if brand.status != BrandStatus::Active {
                return Err(ServiceError::InvalidParams("品牌已停用".to_owned()));
            }
            Some(brand_id)
        }
        None => None,
    };

    let name = normalize_name(&input.name)?;
    let subtitle = normalize_subtitle(input.subtitle)?;
    let description = normalize_optional(input.description);

    Ok(product::create(
        db,
        NewProduct {
            id: Uuid::now_v7(),
            shop_id,
            category_id,
            brand_id,
            name,
            subtitle,
            description,
            status: ProductStatus::Draft,
        },
    )
    .await?)
}

fn parse_uuid(raw: &str, label: &str) -> Result<Uuid, ServiceError> {
    Uuid::parse_str(raw.trim())
        .map_err(|_| ServiceError::InvalidParams(format!("{label}格式不正确")))
}

fn normalize_name(raw: &str) -> Result<String, ServiceError> {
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

fn normalize_subtitle(raw: Option<String>) -> Result<Option<String>, ServiceError> {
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

fn normalize_optional(raw: Option<String>) -> Option<String> {
    raw.map(|value| value.trim().to_owned())
        .filter(|value| !value.is_empty())
}
