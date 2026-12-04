use sea_orm::ConnectionTrait;
use uuid::Uuid;

use crate::model::products::Model;
use crate::model::sea_orm_active_enums::ProductStatus;
use crate::service::error::ServiceError;
use crate::store::product::{self, NewProduct};

const MAX_NAME_CHARS: usize = 255;

#[derive(Debug)]
pub struct CreateProductInput {
    pub name: String,
    pub description: Option<String>,
    pub cover_image_key: Option<String>,
}

/// 创建商品：校验 → 查重名 → 生成 UUID → 写库。
pub async fn create_product<C: ConnectionTrait>(
    db: &C,
    shop_id: Uuid,
    input: CreateProductInput,
) -> Result<Model, ServiceError> {
    let name = normalize_name(&input.name)?;

    if product::find_by_shop_and_name(db, shop_id, &name)
        .await?
        .is_some()
    {
        return Err(ServiceError::Conflict("这个店铺已经有同名商品".to_owned()));
    }

    let description = normalize_optional(input.description);
    let cover_image_key = normalize_optional(input.cover_image_key);
    if let Some(key) = &cover_image_key {
        let prefix = format!("products/{shop_id}/");
        if !key.starts_with(&prefix) {
            return Err(ServiceError::InvalidParams(
                "封面图不属于这个店铺".to_owned(),
            ));
        }
    }

    Ok(product::create(
        db,
        NewProduct {
            id: Uuid::now_v7(),
            shop_id,
            name,
            description,
            cover_image_key,
            status: ProductStatus::OffShelf,
        },
    )
    .await?)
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

fn normalize_optional(raw: Option<String>) -> Option<String> {
    raw.map(|value| value.trim().to_owned())
        .filter(|value| !value.is_empty())
}
