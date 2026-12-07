use std::collections::{HashMap, HashSet};

use sea_orm::entity::prelude::DateTimeWithTimeZone;
use sea_orm::{ConnectionTrait, DatabaseConnection, TransactionTrait};
use uuid::Uuid;

use crate::model::categories::Model as CategoryModel;
use crate::model::products::Model;
use crate::model::sea_orm_active_enums::{
    AttributeInputType, BrandStatus, ProductStatus, SkuStatus,
};
use crate::service::category as category_rules;
use crate::service::error::ServiceError;
use crate::store::product::{self, NewProduct};
use crate::store::product_attribute_value::{self, NewProductAttributeValue};
use crate::store::product_image::{self, NewProductImage};
use crate::store::product_moderation::{self, NewModerationLog};
use crate::store::product_sku::{self, NewProductSku};
use crate::store::sku_spec_value::{self, NewSkuSpecValue};
use crate::store::{attribute, brand, category, spec_group, spec_value};
use media::MediaStore;

const MAX_NAME_CHARS: usize = 255;
const MAX_SUBTITLE_CHARS: usize = 255;
const MAX_SKU_CODE_CHARS: usize = 64;
const MAX_IMAGE_KEY_CHARS: usize = 255;
const MAX_MODERATION_REASON_CHARS: usize = 200;

#[derive(Debug)]
pub struct CreateProductInput {
    pub category_id: String,
    pub brand_id: Option<String>,
    pub name: String,
    pub subtitle: Option<String>,
    pub description: Option<String>,
    pub images: Vec<CreateProductImageInput>,
    pub skus: Vec<CreateProductSkuInput>,
    pub attributes: Vec<CreateProductAttributeInput>,
}

#[derive(Debug)]
pub struct CreateProductImageInput {
    pub image_key: String,
    pub sort_order: i32,
    pub is_cover: bool,
}

#[derive(Debug)]
pub struct CreateProductSkuInput {
    pub sku_code: Option<String>,
    pub spec_value_ids: Vec<String>,
    pub price_cents: i32,
    pub original_price_cents: Option<i32>,
}

#[derive(Debug)]
pub struct CreateProductAttributeInput {
    pub attribute_id: String,
    pub option_id: Option<String>,
    pub value_text: Option<String>,
}

#[derive(Debug)]
pub struct UpdateProductInput {
    pub name: Option<String>,
    pub subtitle: Option<String>,
    pub description: Option<String>,
    /// `None` = 不修改；`Some("")` = 清空品牌
    pub brand_id: Option<String>,
}

#[derive(Debug)]
pub struct UpdateSkuInput {
    pub sku_code: Option<String>,
    pub status: Option<String>,
}

#[derive(Debug)]
pub struct UpdateSkuPriceInput {
    /// `None` = 不修改
    pub price_cents: Option<i32>,
    /// `None` = 不修改；`Some(0)` = 清空划线价
    pub original_price_cents: Option<i32>,
}

#[derive(Debug)]
pub struct ListProductsInput {
    pub status: Option<String>,
    pub archived: Option<bool>,
    pub keyword: Option<String>,
    pub page: i32,
    pub page_size: i32,
}

#[derive(Debug)]
pub struct ListOperatorProductsInput {
    pub status: Option<String>,
    pub shop_id: Option<String>,
    pub archived: bool,
    pub keyword: Option<String>,
    pub page: i32,
    pub page_size: i32,
}

#[derive(Debug)]
pub struct ProductList {
    pub items: Vec<ProductListItem>,
    pub total: u64,
    pub page: u32,
    pub page_size: u32,
}

#[derive(Debug)]
pub struct ProductListItem {
    pub id: Uuid,
    pub shop_id: Uuid,
    pub name: String,
    pub subtitle: Option<String>,
    pub status: ProductStatus,
    pub archived: bool,
    pub forced_off_shelf: bool,
    pub cover_image_key: Option<String>,
    pub min_price_cents: i32,
    pub max_price_cents: i32,
    pub sku_count: i64,
    pub created_at: DateTimeWithTimeZone,
    pub updated_at: DateTimeWithTimeZone,
}

#[derive(Debug)]
pub struct ProductDetail {
    pub product: Model,
    pub archived: bool,
    pub category_name: String,
    pub brand_name: Option<String>,
    pub images: Vec<ProductImageDetail>,
    pub skus: Vec<ProductSkuDetail>,
    pub attributes: Vec<ProductAttributeDetail>,
}

#[derive(Debug)]
pub struct ProductImageDetail {
    pub image_key: String,
    pub sort_order: i32,
    pub is_cover: bool,
}

#[derive(Debug)]
pub struct ProductSkuDetail {
    pub id: Uuid,
    pub sku_code: Option<String>,
    pub spec_values: Vec<ProductSpecValueDetail>,
    pub price_cents: i32,
    pub original_price_cents: Option<i32>,
    pub status: SkuStatus,
}

#[derive(Debug)]
pub struct ProductSpecValueDetail {
    pub group_id: Uuid,
    pub group_name: String,
    pub value_id: Uuid,
    pub value: String,
}

#[derive(Debug)]
pub struct ProductAttributeDetail {
    pub attribute_id: Uuid,
    pub name: String,
    pub input_type: AttributeInputType,
    pub value: String,
    pub sort_order: i32,
}

#[derive(Debug)]
pub struct ListPublicProductsInput {
    pub category_id: Option<String>,
    pub page: i32,
    pub page_size: i32,
}

#[derive(Debug)]
pub struct PublicProductList {
    pub items: Vec<PublicProductListItem>,
    pub total: u64,
    pub page: u32,
    pub page_size: u32,
}

#[derive(Debug)]
pub struct PublicProductListItem {
    pub id: Uuid,
    pub name: String,
    pub subtitle: Option<String>,
    pub cover_image_key: Option<String>,
    pub min_price_cents: i32,
    pub max_price_cents: i32,
}

#[derive(Debug)]
pub struct PublicProductDetail {
    pub product: Model,
    pub category_name: String,
    pub images: Vec<ProductImageDetail>,
    pub skus: Vec<PublicSkuDetail>,
    pub attributes: Vec<PublicAttributeDetail>,
}

#[derive(Debug)]
pub struct PublicSkuDetail {
    pub id: Uuid,
    pub spec_values: Vec<PublicSpecValueDetail>,
    pub price_cents: i32,
    pub original_price_cents: Option<i32>,
}

#[derive(Debug)]
pub struct PublicSpecValueDetail {
    pub group_name: String,
    pub value: String,
}

#[derive(Debug)]
pub struct PublicAttributeDetail {
    pub name: String,
    pub value: String,
    pub sort_order: i32,
}

/// 创建商品：校验全部通过后，一个事务写完商品、图片、SKU、参数。
pub async fn create_product(
    db: &DatabaseConnection,
    shop_id: Uuid,
    input: CreateProductInput,
) -> Result<Model, ServiceError> {
    let txn = db.begin().await?;

    let category_id = validate_category(&txn, &input.category_id).await?;
    let brand_id = validate_brand(&txn, input.brand_id).await?;
    let name = normalize_name(&input.name)?;
    let subtitle = normalize_subtitle(input.subtitle)?;
    let description = normalize_optional(input.description);

    let product_id = Uuid::now_v7();
    let images = build_images(shop_id, product_id, input.images)?;
    let sku_insert = build_skus(&txn, product_id, input.skus).await?;
    let attributes = build_attributes(&txn, product_id, category_id, input.attributes).await?;

    let product = product::create(
        &txn,
        NewProduct {
            id: product_id,
            shop_id,
            category_id,
            brand_id,
            name,
            subtitle,
            description,
            status: ProductStatus::Draft,
        },
    )
    .await?;

    product_image::create_many(&txn, images).await?;
    product_sku::create_many(&txn, sku_insert.skus).await?;
    sku_spec_value::create_many(&txn, sku_insert.spec_values).await?;
    product_attribute_value::create_many(&txn, attributes).await?;

    txn.commit().await?;
    Ok(product)
}

pub async fn archive_product(
    db: &DatabaseConnection,
    shop_id: Uuid,
    raw_product_id: &str,
) -> Result<ProductDetail, ServiceError> {
    let product_id = parse_uuid(raw_product_id, "商品编号")?;
    let product = product::find_by_id_and_shop(db, product_id, shop_id)
        .await?
        .ok_or_else(|| ServiceError::StateChanged("商品不存在".to_owned()))?;

    if product.archived_at.is_none() {
        product::archive(db, product.id)
            .await?
            .ok_or_else(|| ServiceError::StateChanged("商品不存在".to_owned()))?;
    }

    get_product(db, shop_id, &product_id.to_string()).await
}

pub async fn restore_product(
    db: &DatabaseConnection,
    shop_id: Uuid,
    raw_product_id: &str,
) -> Result<ProductDetail, ServiceError> {
    let product_id = parse_uuid(raw_product_id, "商品编号")?;
    let product = product::find_by_id_and_shop(db, product_id, shop_id)
        .await?
        .ok_or_else(|| ServiceError::StateChanged("商品不存在".to_owned()))?;

    if product.archived_at.is_some() {
        product::restore(db, product.id)
            .await?
            .ok_or_else(|| ServiceError::StateChanged("商品不存在".to_owned()))?;
    }

    get_product(db, shop_id, &product_id.to_string()).await
}

pub async fn update_product(
    db: &DatabaseConnection,
    shop_id: Uuid,
    raw_product_id: &str,
    input: UpdateProductInput,
) -> Result<ProductDetail, ServiceError> {
    let product_id = parse_uuid(raw_product_id, "商品编号")?;
    let current = product::find_by_id_and_shop(db, product_id, shop_id)
        .await?
        .ok_or_else(|| ServiceError::StateChanged("商品不存在".to_owned()))?;
    ensure_not_archived(&current)?;

    let name = match input.name {
        Some(raw) => normalize_name(&raw)?,
        None => current.name.clone(),
    };
    let subtitle = match input.subtitle {
        Some(raw) => normalize_subtitle(Some(raw))?,
        None => current.subtitle.clone(),
    };
    let description = match input.description {
        Some(raw) => normalize_optional(Some(raw)),
        None => current.description.clone(),
    };
    let brand_id = match input.brand_id {
        Some(raw) => validate_brand(db, Some(raw)).await?,
        None => current.brand_id,
    };

    product::update_fields(db, product_id, &name, subtitle, description, brand_id)
        .await?
        .ok_or_else(|| ServiceError::StateChanged("商品不存在".to_owned()))?;

    get_product(db, shop_id, &product_id.to_string()).await
}

pub async fn replace_attributes(
    db: &DatabaseConnection,
    shop_id: Uuid,
    raw_product_id: &str,
    attributes: Vec<CreateProductAttributeInput>,
) -> Result<ProductDetail, ServiceError> {
    let product_id = parse_uuid(raw_product_id, "商品编号")?;
    let txn = db.begin().await?;

    let product = product::find_by_id_and_shop(&txn, product_id, shop_id)
        .await?
        .ok_or_else(|| ServiceError::StateChanged("商品不存在".to_owned()))?;
    ensure_not_archived(&product)?;

    let rows = build_attributes(&txn, product.id, product.category_id, attributes).await?;
    product_attribute_value::delete_by_product(&txn, product.id).await?;
    product_attribute_value::create_many(&txn, rows).await?;

    txn.commit().await?;

    get_product(db, shop_id, &product_id.to_string()).await
}

pub async fn add_sku(
    db: &DatabaseConnection,
    shop_id: Uuid,
    raw_product_id: &str,
    input: CreateProductSkuInput,
) -> Result<ProductDetail, ServiceError> {
    let product_id = parse_uuid(raw_product_id, "商品编号")?;
    let txn = db.begin().await?;

    let product = product::find_by_id_and_shop(&txn, product_id, shop_id)
        .await?
        .ok_or_else(|| ServiceError::StateChanged("商品不存在".to_owned()))?;
    ensure_not_archived(&product)?;

    let mut parsed = parse_sku_inputs(vec![input])?;
    let parsed = parsed
        .pop()
        .ok_or_else(|| ServiceError::Internal("SKU 解析结果为空".to_owned()))?;

    let values = spec_value::find_by_ids(&txn, &parsed.spec_value_ids).await?;
    let value_map = values
        .into_iter()
        .map(|value| (value.id, value))
        .collect::<HashMap<_, _>>();

    let mut groups = HashSet::new();
    let mut sku_specs = Vec::with_capacity(parsed.spec_value_ids.len());
    for value_id in &parsed.spec_value_ids {
        let value = value_map
            .get(value_id)
            .ok_or_else(|| ServiceError::InvalidParams("规格值不存在".to_owned()))?;
        if !groups.insert(value.spec_group_id) {
            return Err(ServiceError::InvalidParams(
                "一个规格组只能选一个值".to_owned(),
            ));
        }
        sku_specs.push((value.spec_group_id, value.id));
    }

    let signature = make_signature(&parsed.spec_value_ids);
    let existing = product_sku::find_by_product(&txn, product.id, None).await?;

    if existing.iter().any(|sku| sku.spec_signature == signature) {
        return Err(ServiceError::InvalidParams("规格组合重复".to_owned()));
    }
    if let Some(code) = &parsed.sku_code {
        if existing
            .iter()
            .any(|sku| sku.sku_code.as_deref() == Some(code))
        {
            return Err(ServiceError::InvalidParams("SKU 编码重复".to_owned()));
        }
    }

    if !existing.is_empty() {
        let sku_ids = existing.iter().map(|sku| sku.id).collect::<Vec<_>>();
        let links = sku_spec_value::find_by_sku_ids(&txn, &sku_ids).await?;
        let first_groups = links
            .iter()
            .filter(|link| link.sku_id == existing[0].id)
            .map(|link| link.spec_group_id)
            .collect::<HashSet<_>>();

        if groups != first_groups {
            return Err(ServiceError::InvalidParams(
                "所有 SKU 必须使用相同的规格组".to_owned(),
            ));
        }
    }

    let sku_id = Uuid::now_v7();
    product_sku::create_many(
        &txn,
        vec![NewProductSku {
            id: sku_id,
            product_id: product.id,
            sku_code: parsed.sku_code,
            spec_signature: signature,
            price_cents: parsed.price_cents,
            original_price_cents: parsed.original_price_cents,
            status: SkuStatus::OnSale,
        }],
    )
    .await?;

    let spec_rows = sku_specs
        .into_iter()
        .map(|(group_id, value_id)| NewSkuSpecValue {
            sku_id,
            spec_group_id: group_id,
            spec_value_id: value_id,
        })
        .collect();
    sku_spec_value::create_many(&txn, spec_rows).await?;

    txn.commit().await?;

    get_product(db, shop_id, &product_id.to_string()).await
}

pub async fn update_sku(
    db: &DatabaseConnection,
    shop_id: Uuid,
    raw_sku_id: &str,
    input: UpdateSkuInput,
) -> Result<ProductDetail, ServiceError> {
    let sku_id = parse_uuid(raw_sku_id, "SKU 编号")?;
    let sku = product_sku::find_by_id(db, sku_id)
        .await?
        .ok_or_else(|| ServiceError::StateChanged("SKU 不存在".to_owned()))?;
    let product = product::find_by_id_and_shop(db, sku.product_id, shop_id)
        .await?
        .ok_or_else(|| ServiceError::StateChanged("商品不存在".to_owned()))?;
    ensure_not_archived(&product)?;

    let sku_code = match input.sku_code {
        Some(raw) => {
            let code = normalize_optional(Some(raw));
            if let Some(code) = &code {
                if code.chars().count() > MAX_SKU_CODE_CHARS {
                    return Err(ServiceError::InvalidParams(format!(
                        "SKU 编码不能超过 {MAX_SKU_CODE_CHARS} 个字符"
                    )));
                }
                let existing = product_sku::find_by_product(db, product.id, None).await?;
                if existing.iter().any(|item| {
                    item.id != sku_id && item.sku_code.as_deref() == Some(code.as_str())
                }) {
                    return Err(ServiceError::InvalidParams("SKU 编码重复".to_owned()));
                }
            }
            code
        }
        None => sku.sku_code.clone(),
    };

    let status = match input.status {
        Some(raw) => match raw.as_str() {
            "on_sale" => SkuStatus::OnSale,
            "off_shelf" => SkuStatus::OffShelf,
            _ => {
                return Err(ServiceError::InvalidParams("SKU 状态值不正确".to_owned()));
            }
        },
        None => sku.status.clone(),
    };

    product_sku::update_fields(db, sku_id, sku_code, status)
        .await?
        .ok_or_else(|| ServiceError::StateChanged("SKU 不存在".to_owned()))?;

    get_product(db, shop_id, &product.id.to_string()).await
}

pub async fn update_sku_price(
    db: &DatabaseConnection,
    shop_id: Uuid,
    raw_sku_id: &str,
    input: UpdateSkuPriceInput,
) -> Result<ProductDetail, ServiceError> {
    let sku_id = parse_uuid(raw_sku_id, "SKU 编号")?;
    let sku = product_sku::find_by_id(db, sku_id)
        .await?
        .ok_or_else(|| ServiceError::StateChanged("SKU 不存在".to_owned()))?;
    let product = product::find_by_id_and_shop(db, sku.product_id, shop_id)
        .await?
        .ok_or_else(|| ServiceError::StateChanged("商品不存在".to_owned()))?;
    ensure_not_archived(&product)?;

    let price_cents = input.price_cents.unwrap_or(sku.price_cents);
    if price_cents < 0 {
        return Err(ServiceError::InvalidParams("价格不能为负".to_owned()));
    }

    let original_price_cents = match input.original_price_cents {
        Some(0) => None,
        Some(value) => Some(value),
        None => sku.original_price_cents,
    };
    if let Some(original) = original_price_cents {
        if original < price_cents {
            return Err(ServiceError::InvalidParams("划线价不能低于现价".to_owned()));
        }
    }

    product_sku::update_price_fields(db, sku_id, price_cents, original_price_cents)
        .await?
        .ok_or_else(|| ServiceError::StateChanged("SKU 不存在".to_owned()))?;

    get_product(db, shop_id, &product.id.to_string()).await
}

pub async fn delete_sku(
    db: &DatabaseConnection,
    shop_id: Uuid,
    raw_sku_id: &str,
) -> Result<ProductDetail, ServiceError> {
    let sku_id = parse_uuid(raw_sku_id, "SKU 编号")?;
    let sku = product_sku::find_by_id(db, sku_id)
        .await?
        .ok_or_else(|| ServiceError::StateChanged("SKU 不存在".to_owned()))?;
    let product = product::find_by_id_and_shop(db, sku.product_id, shop_id)
        .await?
        .ok_or_else(|| ServiceError::StateChanged("商品不存在".to_owned()))?;
    ensure_not_archived(&product)?;

    if product_sku::count_by_product(db, product.id).await? <= 1 {
        return Err(ServiceError::StateChanged("至少保留一个 SKU".to_owned()));
    }

    product_sku::delete(db, sku_id).await?;

    get_product(db, shop_id, &product.id.to_string()).await
}

pub async fn replace_images(
    db: &DatabaseConnection,
    media: &MediaStore,
    shop_id: Uuid,
    raw_product_id: &str,
    images: Vec<CreateProductImageInput>,
) -> Result<ProductDetail, ServiceError> {
    let product_id = parse_uuid(raw_product_id, "商品编号")?;
    let txn = db.begin().await?;

    let product = product::find_by_id_and_shop(&txn, product_id, shop_id)
        .await?
        .ok_or_else(|| ServiceError::StateChanged("商品不存在".to_owned()))?;
    ensure_not_archived(&product)?;

    let new_images = build_images(shop_id, product.id, images)?;
    let new_keys = new_images
        .iter()
        .map(|image| image.image_key.clone())
        .collect::<HashSet<_>>();
    let old_images = product_image::find_by_product(&txn, product.id).await?;

    product_image::delete_by_product(&txn, product.id).await?;
    product_image::create_many(&txn, new_images).await?;
    txn.commit().await?;

    for image in old_images {
        if new_keys.contains(&image.image_key) {
            continue;
        }
        if let Err(err) = media.delete(&image.image_key).await {
            tracing::warn!(
                image_key = %image.image_key,
                error = %err,
                "删除旧商品图片失败，留下孤儿对象"
            );
        }
    }

    get_product(db, shop_id, &product_id.to_string()).await
}

pub async fn publish_product(
    db: &DatabaseConnection,
    shop_id: Uuid,
    raw_product_id: &str,
) -> Result<Model, ServiceError> {
    let product_id = parse_uuid(raw_product_id, "商品编号")?;
    let txn = db.begin().await?;

    let product = product::find_by_id_and_shop_for_update(&txn, product_id, shop_id)
        .await?
        .ok_or_else(|| ServiceError::StateChanged("商品不存在".to_owned()))?;
    ensure_not_archived(&product)?;
    ensure_not_forced_off_shelf(&product)?;

    if product.status == ProductStatus::OnSale {
        txn.commit().await?;
        return Ok(product);
    }

    validate_publishable(&txn, &product).await?;
    let product = product::update_status(&txn, product.id, ProductStatus::OnSale).await?;
    txn.commit().await?;
    Ok(product)
}

pub async fn off_shelf_product(
    db: &DatabaseConnection,
    shop_id: Uuid,
    raw_product_id: &str,
) -> Result<Model, ServiceError> {
    let product_id = parse_uuid(raw_product_id, "商品编号")?;
    let txn = db.begin().await?;

    let product = product::find_by_id_and_shop_for_update(&txn, product_id, shop_id)
        .await?
        .ok_or_else(|| ServiceError::StateChanged("商品不存在".to_owned()))?;
    ensure_not_archived(&product)?;

    match product.status {
        ProductStatus::Draft => {
            return Err(ServiceError::StateChanged("商品还没上架".to_owned()));
        }
        ProductStatus::OffShelf => {
            txn.commit().await?;
            return Ok(product);
        }
        ProductStatus::OnSale => {}
    }

    let product = product::update_status(&txn, product.id, ProductStatus::OffShelf).await?;
    txn.commit().await?;
    Ok(product)
}

pub async fn force_off_shelf_product(
    db: &DatabaseConnection,
    raw_product_id: &str,
    operator_id: Uuid,
    reason: &str,
) -> Result<ProductDetail, ServiceError> {
    let product_id = parse_uuid(raw_product_id, "商品编号")?;
    let reason = normalize_moderation_reason(reason)?;
    let txn = db.begin().await?;

    let product = product::find_by_id(&txn, product_id)
        .await?
        .ok_or_else(|| ServiceError::StateChanged("商品不存在".to_owned()))?;
    ensure_not_archived(&product)?;
    if product.status != ProductStatus::OnSale {
        return Err(ServiceError::StateChanged("商品不在售".to_owned()));
    }

    product::force_off_shelf(&txn, product_id, operator_id, reason.clone())
        .await?
        .ok_or_else(|| ServiceError::StateChanged("商品不存在".to_owned()))?;

    product_moderation::create(
        &txn,
        NewModerationLog {
            id: Uuid::now_v7(),
            product_id,
            shop_id: product.shop_id,
            operator_id,
            action: "force_off_shelf".to_owned(),
            reason: Some(reason),
        },
    )
    .await?;

    txn.commit().await?;
    get_operator_product(db, &product_id.to_string()).await
}

pub async fn allow_publish_product(
    db: &DatabaseConnection,
    raw_product_id: &str,
    operator_id: Uuid,
) -> Result<ProductDetail, ServiceError> {
    let product_id = parse_uuid(raw_product_id, "商品编号")?;
    let txn = db.begin().await?;

    let product = product::find_by_id(&txn, product_id)
        .await?
        .ok_or_else(|| ServiceError::StateChanged("商品不存在".to_owned()))?;
    ensure_not_archived(&product)?;
    if product.forced_off_shelf_at.is_none() {
        return Err(ServiceError::StateChanged("商品没有被强制下架".to_owned()));
    }

    product::allow_publish(&txn, product_id)
        .await?
        .ok_or_else(|| ServiceError::StateChanged("商品不存在".to_owned()))?;

    product_moderation::create(
        &txn,
        NewModerationLog {
            id: Uuid::now_v7(),
            product_id,
            shop_id: product.shop_id,
            operator_id,
            action: "allow_publish".to_owned(),
            reason: None,
        },
    )
    .await?;

    txn.commit().await?;
    get_operator_product(db, &product_id.to_string()).await
}

#[derive(Debug)]
pub struct ModerationLogPage {
    pub items: Vec<crate::model::product_moderation_logs::Model>,
    pub total: u64,
    pub page: u32,
    pub page_size: u32,
}

pub async fn list_moderation_logs(
    db: &DatabaseConnection,
    raw_product_id: &str,
    page: u32,
    page_size: u32,
) -> Result<ModerationLogPage, ServiceError> {
    let product_id = parse_uuid(raw_product_id, "商品编号")?;
    let page = page.max(1);
    let page_size = page_size.clamp(1, 100);

    product::find_by_id(db, product_id)
        .await?
        .ok_or_else(|| ServiceError::StateChanged("商品不存在".to_owned()))?;

    let (items, total) =
        product_moderation::list_page(db, product_id, page as u64, page_size as u64).await?;

    Ok(ModerationLogPage {
        items,
        total,
        page,
        page_size,
    })
}

fn normalize_moderation_reason(raw: &str) -> Result<String, ServiceError> {
    let reason = raw.trim();
    let length = reason.chars().count();

    if !(2..=MAX_MODERATION_REASON_CHARS).contains(&length) {
        return Err(ServiceError::InvalidParams(format!(
            "强制下架原因长度必须在 2–{MAX_MODERATION_REASON_CHARS} 个字符之间"
        )));
    }

    Ok(reason.to_owned())
}

async fn validate_publishable<C: ConnectionTrait>(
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

async fn validate_category<C: ConnectionTrait>(db: &C, raw: &str) -> Result<Uuid, ServiceError> {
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

async fn validate_brand<C: ConnectionTrait>(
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

fn build_images(
    shop_id: Uuid,
    product_id: Uuid,
    inputs: Vec<CreateProductImageInput>,
) -> Result<Vec<NewProductImage>, ServiceError> {
    if inputs.is_empty() {
        return Err(ServiceError::InvalidParams("至少需要一张图片".to_owned()));
    }

    let cover_count = inputs.iter().filter(|image| image.is_cover).count();
    if cover_count == 0 {
        return Err(ServiceError::InvalidParams("必须指定一张封面".to_owned()));
    }
    if cover_count > 1 {
        return Err(ServiceError::InvalidParams("只能有一张封面".to_owned()));
    }

    let prefix = format!("products/{shop_id}/");
    let mut sort_orders = HashSet::new();
    let mut image_keys = HashSet::new();
    let mut images = Vec::with_capacity(inputs.len());

    for input in inputs {
        if input.sort_order < 0 {
            return Err(ServiceError::InvalidParams("图片顺序不能为负".to_owned()));
        }
        if !sort_orders.insert(input.sort_order) {
            return Err(ServiceError::InvalidParams("图片顺序不能重复".to_owned()));
        }

        let image_key = input.image_key.trim();
        if image_key.is_empty() || !image_key.starts_with(&prefix) {
            return Err(ServiceError::InvalidParams("图片不属于这个店铺".to_owned()));
        }
        if image_key.chars().count() > MAX_IMAGE_KEY_CHARS {
            return Err(ServiceError::InvalidParams(format!(
                "图片地址不能超过 {MAX_IMAGE_KEY_CHARS} 个字符"
            )));
        }
        if !image_keys.insert(image_key.to_owned()) {
            return Err(ServiceError::InvalidParams("图片重复".to_owned()));
        }

        images.push(NewProductImage {
            id: Uuid::now_v7(),
            product_id,
            image_key: image_key.to_owned(),
            sort_order: input.sort_order,
            is_cover: input.is_cover,
        });
    }

    Ok(images)
}

struct ParsedSku {
    sku_code: Option<String>,
    spec_value_ids: Vec<Uuid>,
    price_cents: i32,
    original_price_cents: Option<i32>,
}

struct SkuInsert {
    skus: Vec<NewProductSku>,
    spec_values: Vec<NewSkuSpecValue>,
}

fn parse_sku_inputs(inputs: Vec<CreateProductSkuInput>) -> Result<Vec<ParsedSku>, ServiceError> {
    if inputs.is_empty() {
        return Err(ServiceError::InvalidParams("至少需要一个 SKU".to_owned()));
    }

    let mut parsed = Vec::with_capacity(inputs.len());
    for input in inputs {
        if input.price_cents < 0 {
            return Err(ServiceError::InvalidParams("价格不能为负".to_owned()));
        }
        if let Some(original) = input.original_price_cents {
            if original < input.price_cents {
                return Err(ServiceError::InvalidParams("划线价不能低于现价".to_owned()));
            }
        }

        let sku_code = normalize_optional(input.sku_code);
        if let Some(code) = &sku_code {
            if code.chars().count() > MAX_SKU_CODE_CHARS {
                return Err(ServiceError::InvalidParams(format!(
                    "SKU 编码不能超过 {MAX_SKU_CODE_CHARS} 个字符"
                )));
            }
        }

        let mut spec_value_ids = Vec::with_capacity(input.spec_value_ids.len());
        for raw in input.spec_value_ids {
            spec_value_ids.push(parse_uuid(&raw, "规格值编号")?);
        }

        parsed.push(ParsedSku {
            sku_code,
            spec_value_ids,
            price_cents: input.price_cents,
            original_price_cents: input.original_price_cents,
        });
    }

    Ok(parsed)
}

async fn build_skus<C: ConnectionTrait>(
    db: &C,
    product_id: Uuid,
    inputs: Vec<CreateProductSkuInput>,
) -> Result<SkuInsert, ServiceError> {
    let parsed = parse_sku_inputs(inputs)?;

    let all_value_ids = parsed
        .iter()
        .flat_map(|sku| sku.spec_value_ids.iter().copied())
        .collect::<Vec<_>>();
    let values = spec_value::find_by_ids(db, &all_value_ids).await?;
    let value_map = values
        .into_iter()
        .map(|value| (value.id, value))
        .collect::<HashMap<_, _>>();

    let mut skus = Vec::with_capacity(parsed.len());
    let mut spec_rows = Vec::new();
    let mut signatures = HashSet::new();
    let mut sku_codes = HashSet::new();
    let mut group_sets = Vec::with_capacity(parsed.len());

    for sku in parsed {
        let mut groups = HashSet::new();
        let mut sku_specs = Vec::with_capacity(sku.spec_value_ids.len());

        for value_id in &sku.spec_value_ids {
            let value = value_map
                .get(value_id)
                .ok_or_else(|| ServiceError::InvalidParams("规格值不存在".to_owned()))?;
            if !groups.insert(value.spec_group_id) {
                return Err(ServiceError::InvalidParams(
                    "一个规格组只能选一个值".to_owned(),
                ));
            }
            sku_specs.push((value.spec_group_id, value.id));
        }

        let signature = make_signature(&sku.spec_value_ids);
        if !signatures.insert(signature.clone()) {
            return Err(ServiceError::InvalidParams("规格组合重复".to_owned()));
        }

        if let Some(code) = &sku.sku_code {
            if !sku_codes.insert(code.clone()) {
                return Err(ServiceError::InvalidParams("SKU 编码重复".to_owned()));
            }
        }

        let sku_id = Uuid::now_v7();
        for (group_id, value_id) in sku_specs {
            spec_rows.push(NewSkuSpecValue {
                sku_id,
                spec_group_id: group_id,
                spec_value_id: value_id,
            });
        }

        group_sets.push(groups);
        skus.push(NewProductSku {
            id: sku_id,
            product_id,
            sku_code: sku.sku_code,
            spec_signature: signature,
            price_cents: sku.price_cents,
            original_price_cents: sku.original_price_cents,
            status: SkuStatus::OnSale,
        });
    }

    let first_groups = group_sets.first().cloned().unwrap_or_default();
    if group_sets.iter().any(|groups| *groups != first_groups) {
        return Err(ServiceError::InvalidParams(
            "所有 SKU 必须使用相同的规格组".to_owned(),
        ));
    }

    Ok(SkuInsert {
        skus,
        spec_values: spec_rows,
    })
}

struct ParsedAttribute {
    attribute_id: Uuid,
    option_id: Option<Uuid>,
    value_text: Option<String>,
}

fn parse_attribute_inputs(
    inputs: Vec<CreateProductAttributeInput>,
) -> Result<Vec<ParsedAttribute>, ServiceError> {
    let mut parsed = Vec::with_capacity(inputs.len());
    let mut seen = HashSet::new();

    for input in inputs {
        let attribute_id = parse_uuid(&input.attribute_id, "参数编号")?;
        if !seen.insert(attribute_id) {
            return Err(ServiceError::InvalidParams("参数重复".to_owned()));
        }

        let option_id = match normalize_optional(input.option_id) {
            Some(raw) => Some(parse_uuid(&raw, "选项编号")?),
            None => None,
        };

        parsed.push(ParsedAttribute {
            attribute_id,
            option_id,
            value_text: normalize_optional(input.value_text),
        });
    }

    Ok(parsed)
}

async fn build_attributes<C: ConnectionTrait>(
    db: &C,
    product_id: Uuid,
    category_id: Uuid,
    inputs: Vec<CreateProductAttributeInput>,
) -> Result<Vec<NewProductAttributeValue>, ServiceError> {
    let definitions = attribute::find_definitions_by_category(db, category_id).await?;
    let definition_map = definitions
        .iter()
        .map(|definition| (definition.id, definition))
        .collect::<HashMap<_, _>>();

    let parsed = parse_attribute_inputs(inputs)?;
    let submitted_ids = parsed
        .iter()
        .map(|attribute| attribute.attribute_id)
        .collect::<HashSet<_>>();

    let option_ids = parsed
        .iter()
        .filter_map(|attribute| attribute.option_id)
        .collect::<Vec<_>>();
    let options = attribute::find_options_by_ids(db, &option_ids).await?;
    let option_map = options
        .into_iter()
        .map(|option| (option.id, option))
        .collect::<HashMap<_, _>>();

    let mut rows = Vec::with_capacity(parsed.len());
    for attribute in parsed {
        let definition = definition_map
            .get(&attribute.attribute_id)
            .ok_or_else(|| ServiceError::InvalidParams("参数不属于这个类目".to_owned()))?;

        match &definition.input_type {
            AttributeInputType::Select => {
                let Some(option_id) = attribute.option_id else {
                    return Err(ServiceError::InvalidParams("该参数必须选择选项".to_owned()));
                };
                if attribute.value_text.is_some() {
                    return Err(ServiceError::InvalidParams(
                        "select 参数不能填写文本".to_owned(),
                    ));
                }
                let option = option_map
                    .get(&option_id)
                    .ok_or_else(|| ServiceError::InvalidParams("选项不存在".to_owned()))?;
                if option.attribute_id != definition.id {
                    return Err(ServiceError::InvalidParams("选项不属于该参数".to_owned()));
                }
                rows.push(NewProductAttributeValue {
                    product_id,
                    attribute_id: definition.id,
                    option_id: Some(option_id),
                    value_text: None,
                });
            }
            AttributeInputType::Text | AttributeInputType::Number => {
                if attribute.option_id.is_some() {
                    return Err(ServiceError::InvalidParams(
                        "text / number 参数不能选择选项".to_owned(),
                    ));
                }
                let Some(value_text) = attribute.value_text else {
                    return Err(ServiceError::InvalidParams("该参数必须填写值".to_owned()));
                };
                if matches!(&definition.input_type, AttributeInputType::Number) {
                    parse_number(&value_text)?;
                }
                rows.push(NewProductAttributeValue {
                    product_id,
                    attribute_id: definition.id,
                    option_id: None,
                    value_text: Some(value_text),
                });
            }
        }
    }

    for definition in &definitions {
        if definition.is_required && !submitted_ids.contains(&definition.id) {
            return Err(ServiceError::InvalidParams(format!(
                "缺少必填参数：{}",
                definition.name
            )));
        }
    }

    Ok(rows)
}

fn parse_uuid(raw: &str, label: &str) -> Result<Uuid, ServiceError> {
    Uuid::parse_str(raw.trim())
        .map_err(|_| ServiceError::InvalidParams(format!("{label}格式不正确")))
}

fn make_signature(value_ids: &[Uuid]) -> String {
    let mut ids = value_ids.to_vec();
    ids.sort();
    ids.iter()
        .map(|id| id.to_string())
        .collect::<Vec<_>>()
        .join(",")
}

fn parse_number(value: &str) -> Result<(), ServiceError> {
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

fn ensure_not_archived(product: &Model) -> Result<(), ServiceError> {
    if product.archived_at.is_some() {
        return Err(ServiceError::StateChanged(
            "商品已归档，请先恢复".to_owned(),
        ));
    }
    Ok(())
}

fn ensure_not_forced_off_shelf(product: &Model) -> Result<(), ServiceError> {
    if product.forced_off_shelf_at.is_some() {
        return Err(ServiceError::StateChanged(
            "商品已被运营强制下架，请等待处理".to_owned(),
        ));
    }
    Ok(())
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

pub async fn list_products(
    db: &DatabaseConnection,
    shop_id: Uuid,
    input: ListProductsInput,
) -> Result<ProductList, ServiceError> {
    let status = parse_product_status(input.status)?;
    if input.page < 1 {
        return Err(ServiceError::InvalidParams("页码必须大于 0".to_owned()));
    }

    let page = input.page as u64;
    let page_size = normalize_page_size(input.page_size);
    let archived = input.archived.unwrap_or(false);
    let keyword = normalize_optional(input.keyword);

    let products = product::list(
        db,
        shop_id,
        status.clone(),
        archived,
        keyword.clone(),
        page,
        page_size,
    )
    .await?;
    let total = product::count(db, shop_id, status, archived, keyword).await?;

    let product_ids = products
        .iter()
        .map(|product| product.id)
        .collect::<Vec<_>>();
    let covers = product_image::find_covers_by_product_ids(db, &product_ids).await?;
    let aggregates = product_sku::aggregate_by_product_ids(db, &product_ids, None).await?;

    let cover_map = covers
        .into_iter()
        .map(|image| (image.product_id, image.image_key))
        .collect::<HashMap<_, _>>();
    let aggregate_map = aggregates
        .into_iter()
        .map(|aggregate| (aggregate.product_id, aggregate))
        .collect::<HashMap<_, _>>();

    let items = products
        .into_iter()
        .map(|product| {
            let aggregate = aggregate_map.get(&product.id);
            ProductListItem {
                id: product.id,
                shop_id: product.shop_id,
                name: product.name,
                subtitle: product.subtitle,
                status: product.status,
                archived: product.archived_at.is_some(),
                forced_off_shelf: product.forced_off_shelf_at.is_some(),
                cover_image_key: cover_map.get(&product.id).cloned(),
                min_price_cents: aggregate.map(|item| item.min_price_cents).unwrap_or(0),
                max_price_cents: aggregate.map(|item| item.max_price_cents).unwrap_or(0),
                sku_count: aggregate.map(|item| item.sku_count).unwrap_or(0),
                created_at: product.created_at,
                updated_at: product.updated_at,
            }
        })
        .collect();

    Ok(ProductList {
        items,
        total,
        page: page as u32,
        page_size: page_size as u32,
    })
}

pub async fn list_operator_products(
    db: &DatabaseConnection,
    input: ListOperatorProductsInput,
) -> Result<ProductList, ServiceError> {
    let status = parse_product_status(input.status)?;
    if input.page < 1 {
        return Err(ServiceError::InvalidParams("页码必须大于 0".to_owned()));
    }

    let shop_id = match input.shop_id {
        Some(raw) if !raw.is_empty() => Some(parse_uuid(&raw, "店铺编号")?),
        _ => None,
    };

    let page = input.page as u64;
    let page_size = normalize_page_size(input.page_size);
    let archived = input.archived;
    let keyword = normalize_optional(input.keyword);

    let products = product::list_operator(
        db,
        status.clone(),
        shop_id,
        archived,
        keyword.clone(),
        page,
        page_size,
    )
    .await?;
    let total = product::count_operator(db, status, shop_id, archived, keyword).await?;

    let product_ids = products
        .iter()
        .map(|product| product.id)
        .collect::<Vec<_>>();
    let covers = product_image::find_covers_by_product_ids(db, &product_ids).await?;
    let aggregates = product_sku::aggregate_by_product_ids(db, &product_ids, None).await?;

    let cover_map = covers
        .into_iter()
        .map(|image| (image.product_id, image.image_key))
        .collect::<HashMap<_, _>>();
    let aggregate_map = aggregates
        .into_iter()
        .map(|aggregate| (aggregate.product_id, aggregate))
        .collect::<HashMap<_, _>>();

    let items = products
        .into_iter()
        .map(|product| {
            let aggregate = aggregate_map.get(&product.id);
            ProductListItem {
                id: product.id,
                shop_id: product.shop_id,
                name: product.name,
                subtitle: product.subtitle,
                status: product.status,
                archived: product.archived_at.is_some(),
                forced_off_shelf: product.forced_off_shelf_at.is_some(),
                cover_image_key: cover_map.get(&product.id).cloned(),
                min_price_cents: aggregate.map(|item| item.min_price_cents).unwrap_or(0),
                max_price_cents: aggregate.map(|item| item.max_price_cents).unwrap_or(0),
                sku_count: aggregate.map(|item| item.sku_count).unwrap_or(0),
                created_at: product.created_at,
                updated_at: product.updated_at,
            }
        })
        .collect();

    Ok(ProductList {
        items,
        total,
        page: page as u32,
        page_size: page_size as u32,
    })
}

pub async fn get_product(
    db: &DatabaseConnection,
    shop_id: Uuid,
    raw_product_id: &str,
) -> Result<ProductDetail, ServiceError> {
    let product_id = parse_uuid(raw_product_id, "商品编号")?;
    let product = product::find_by_id_and_shop(db, product_id, shop_id)
        .await?
        .ok_or_else(|| ServiceError::StateChanged("商品不存在".to_owned()))?;

    build_product_detail(db, product).await
}

pub async fn get_operator_product(
    db: &DatabaseConnection,
    raw_product_id: &str,
) -> Result<ProductDetail, ServiceError> {
    let product_id = parse_uuid(raw_product_id, "商品编号")?;
    let product = product::find_by_id(db, product_id)
        .await?
        .ok_or_else(|| ServiceError::StateChanged("商品不存在".to_owned()))?;

    build_product_detail(db, product).await
}

async fn build_product_detail(
    db: &DatabaseConnection,
    product: Model,
) -> Result<ProductDetail, ServiceError> {
    let category = category::find_by_id(db, product.category_id)
        .await?
        .ok_or_else(|| ServiceError::Internal("类目不存在".to_owned()))?;

    let brand_name = match product.brand_id {
        Some(brand_id) => Some(
            brand::find_by_id(db, brand_id)
                .await?
                .ok_or_else(|| ServiceError::Internal("品牌不存在".to_owned()))?
                .name,
        ),
        None => None,
    };

    let images = product_image::find_by_product(db, product.id)
        .await?
        .into_iter()
        .map(|image| ProductImageDetail {
            image_key: image.image_key,
            sort_order: image.sort_order,
            is_cover: image.is_cover,
        })
        .collect();

    let skus = product_sku::find_by_product(db, product.id, None).await?;
    let skus = build_sku_details(db, skus).await?;

    let attribute_values = product_attribute_value::find_by_product(db, product.id).await?;
    let attributes = build_attribute_details(db, product.category_id, attribute_values).await?;

    let archived = product.archived_at.is_some();

    Ok(ProductDetail {
        product,
        archived,
        category_name: category.name,
        brand_name,
        images,
        skus,
        attributes,
    })
}

async fn build_sku_details<C: ConnectionTrait>(
    db: &C,
    skus: Vec<crate::model::product_skus::Model>,
) -> Result<Vec<ProductSkuDetail>, ServiceError> {
    if skus.is_empty() {
        return Ok(Vec::new());
    }

    let sku_ids = skus.iter().map(|sku| sku.id).collect::<Vec<_>>();
    let links = sku_spec_value::find_by_sku_ids(db, &sku_ids).await?;

    let value_ids = links
        .iter()
        .map(|link| link.spec_value_id)
        .collect::<Vec<_>>();
    let values = spec_value::find_by_ids(db, &value_ids).await?;
    let value_map = values
        .into_iter()
        .map(|value| (value.id, value))
        .collect::<HashMap<_, _>>();

    let group_ids = links
        .iter()
        .map(|link| link.spec_group_id)
        .collect::<Vec<_>>();
    let groups = spec_group::find_by_ids(db, &group_ids).await?;
    let group_map = groups
        .into_iter()
        .map(|group| (group.id, group))
        .collect::<HashMap<_, _>>();

    let mut specs_by_sku: HashMap<Uuid, Vec<(Uuid, Uuid)>> = HashMap::new();
    for link in links {
        specs_by_sku
            .entry(link.sku_id)
            .or_default()
            .push((link.spec_group_id, link.spec_value_id));
    }

    let mut details = Vec::with_capacity(skus.len());
    for sku in skus {
        let mut spec_values = Vec::new();
        if let Some(links) = specs_by_sku.get(&sku.id) {
            for (group_id, value_id) in links {
                let value = value_map
                    .get(value_id)
                    .ok_or_else(|| ServiceError::Internal("规格值不存在".to_owned()))?;
                let group = group_map
                    .get(group_id)
                    .ok_or_else(|| ServiceError::Internal("规格组不存在".to_owned()))?;
                spec_values.push(ProductSpecValueDetail {
                    group_id: group.id,
                    group_name: group.name.clone(),
                    value_id: value.id,
                    value: value.value.clone(),
                });
            }
        }
        spec_values.sort_by_key(|item| {
            group_map
                .get(&item.group_id)
                .map(|group| group.sort_order)
                .unwrap_or(0)
        });

        details.push(ProductSkuDetail {
            id: sku.id,
            sku_code: sku.sku_code,
            spec_values,
            price_cents: sku.price_cents,
            original_price_cents: sku.original_price_cents,
            status: sku.status,
        });
    }

    Ok(details)
}

async fn build_attribute_details<C: ConnectionTrait>(
    db: &C,
    category_id: Uuid,
    values: Vec<crate::model::product_attribute_values::Model>,
) -> Result<Vec<ProductAttributeDetail>, ServiceError> {
    if values.is_empty() {
        return Ok(Vec::new());
    }

    let definitions = attribute::find_definitions_by_category(db, category_id).await?;
    let definition_map = definitions
        .into_iter()
        .map(|definition| (definition.id, definition))
        .collect::<HashMap<_, _>>();

    let option_ids = values
        .iter()
        .filter_map(|value| value.option_id)
        .collect::<Vec<_>>();
    let options = attribute::find_options_by_ids(db, &option_ids).await?;
    let option_map = options
        .into_iter()
        .map(|option| (option.id, option))
        .collect::<HashMap<_, _>>();

    let mut details = Vec::with_capacity(values.len());
    for value in values {
        let definition = definition_map
            .get(&value.attribute_id)
            .ok_or_else(|| ServiceError::Internal("参数定义不存在".to_owned()))?;

        let display = match value.option_id {
            Some(option_id) => option_map
                .get(&option_id)
                .map(|option| option.value.clone())
                .ok_or_else(|| ServiceError::Internal("参数选项不存在".to_owned()))?,
            None => value.value_text.unwrap_or_default(),
        };

        details.push(ProductAttributeDetail {
            attribute_id: definition.id,
            name: definition.name.clone(),
            input_type: definition.input_type.clone(),
            value: display,
            sort_order: definition.sort_order,
        });
    }

    details.sort_by_key(|detail| detail.sort_order);
    Ok(details)
}

fn parse_product_status(raw: Option<String>) -> Result<Option<ProductStatus>, ServiceError> {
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

fn normalize_page_size(page_size: i32) -> u64 {
    if page_size <= 0 {
        return 20;
    }
    page_size.min(100) as u64
}

pub async fn list_public_products(
    db: &DatabaseConnection,
    input: ListPublicProductsInput,
) -> Result<PublicProductList, ServiceError> {
    if input.page < 1 {
        return Err(ServiceError::InvalidParams("页码必须大于 0".to_owned()));
    }

    let page = input.page as u64;
    let page_size = normalize_page_size(input.page_size);

    let categories = category::find_all(db).await?;
    let active_ids = categories
        .iter()
        .filter(|category| category_rules::effective_active(&categories, category.id))
        .map(|category| category.id)
        .collect::<Vec<_>>();

    let category_ids = match normalize_optional(input.category_id) {
        Some(raw) => {
            let root_id = parse_uuid(&raw, "类目编号")?;
            if !active_ids.contains(&root_id) {
                return Err(ServiceError::InvalidParams("类目不存在或已停用".to_owned()));
            }
            collect_category_ids(&categories, root_id)
                .into_iter()
                .filter(|id| active_ids.contains(id))
                .collect::<Vec<_>>()
        }
        None => active_ids,
    };

    let products = product::list_public(db, &category_ids, page, page_size).await?;
    let total = product::count_public(db, &category_ids).await?;

    let product_ids = products
        .iter()
        .map(|product| product.id)
        .collect::<Vec<_>>();
    let covers = product_image::find_covers_by_product_ids(db, &product_ids).await?;
    let aggregates =
        product_sku::aggregate_by_product_ids(db, &product_ids, Some(SkuStatus::OnSale)).await?;

    let cover_map = covers
        .into_iter()
        .map(|image| (image.product_id, image.image_key))
        .collect::<HashMap<_, _>>();
    let aggregate_map = aggregates
        .into_iter()
        .map(|aggregate| (aggregate.product_id, aggregate))
        .collect::<HashMap<_, _>>();

    let items = products
        .into_iter()
        .map(|product| {
            let aggregate = aggregate_map.get(&product.id);
            PublicProductListItem {
                id: product.id,
                name: product.name,
                subtitle: product.subtitle,
                cover_image_key: cover_map.get(&product.id).cloned(),
                min_price_cents: aggregate.map(|item| item.min_price_cents).unwrap_or(0),
                max_price_cents: aggregate.map(|item| item.max_price_cents).unwrap_or(0),
            }
        })
        .collect();

    Ok(PublicProductList {
        items,
        total,
        page: page as u32,
        page_size: page_size as u32,
    })
}

pub async fn get_public_product(
    db: &DatabaseConnection,
    raw_product_id: &str,
) -> Result<PublicProductDetail, ServiceError> {
    let product_id = parse_uuid(raw_product_id, "商品编号")?;
    let product = product::find_public_by_id(db, product_id)
        .await?
        .ok_or_else(|| ServiceError::StateChanged("商品不存在".to_owned()))?;

    let categories = category::find_all(db).await?;
    let category = categories
        .iter()
        .find(|item| item.id == product.category_id)
        .ok_or_else(|| ServiceError::StateChanged("商品不存在".to_owned()))?;
    if !category_rules::effective_active(&categories, category.id) {
        return Err(ServiceError::StateChanged("商品不存在".to_owned()));
    }

    let images = product_image::find_by_product(db, product.id)
        .await?
        .into_iter()
        .map(|image| ProductImageDetail {
            image_key: image.image_key,
            sort_order: image.sort_order,
            is_cover: image.is_cover,
        })
        .collect();

    let skus = product_sku::find_by_product(db, product.id, Some(SkuStatus::OnSale)).await?;
    let skus = build_sku_details(db, skus)
        .await?
        .into_iter()
        .map(|sku| PublicSkuDetail {
            id: sku.id,
            spec_values: sku
                .spec_values
                .into_iter()
                .map(|spec| PublicSpecValueDetail {
                    group_name: spec.group_name,
                    value: spec.value,
                })
                .collect(),
            price_cents: sku.price_cents,
            original_price_cents: sku.original_price_cents,
        })
        .collect();

    let attribute_values = product_attribute_value::find_by_product(db, product.id).await?;
    let attributes = build_attribute_details(db, product.category_id, attribute_values)
        .await?
        .into_iter()
        .map(|attribute| PublicAttributeDetail {
            name: attribute.name,
            value: attribute.value,
            sort_order: attribute.sort_order,
        })
        .collect();

    Ok(PublicProductDetail {
        product,
        category_name: category.name.clone(),
        images,
        skus,
        attributes,
    })
}

fn collect_category_ids(categories: &[CategoryModel], root_id: Uuid) -> Vec<Uuid> {
    let mut ids = vec![root_id];
    let mut index = 0;

    while index < ids.len() {
        let parent_id = ids[index];
        for category in categories {
            if category.parent_id == Some(parent_id) && !ids.contains(&category.id) {
                ids.push(category.id);
            }
        }
        index += 1;
    }

    ids
}
