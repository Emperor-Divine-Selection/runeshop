use std::collections::HashSet;

use sea_orm::{DatabaseConnection, TransactionTrait};
use uuid::Uuid;

use media::MediaStore;

use crate::service::audit::{self, AuditContext};
use crate::service::error::ServiceError;
use crate::service::media_upload;
use crate::store::{product, product_attribute_value, product_image};

use super::build::{build_attributes, build_images};
use super::read::get_product;
use super::support::{
    ensure_not_archived, normalize_name, normalize_optional, normalize_subtitle, parse_uuid,
};
use super::types::{
    CreateProductAttributeInput, CreateProductImageInput, ProductDetail, UpdateProductInput,
};
use super::validate::validate_brand;

pub async fn update_product(
    db: &DatabaseConnection,
    shop_id: Uuid,
    raw_product_id: &str,
    input: UpdateProductInput,
    audit_ctx: &AuditContext,
) -> Result<ProductDetail, ServiceError> {
    let product_id = parse_uuid(raw_product_id, "商品编号")?;
    let txn = db.begin().await?;
    let current = product::find_by_id_and_shop(&txn, product_id, shop_id)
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
        Some(raw) => validate_brand(&txn, Some(raw)).await?,
        None => current.brand_id,
    };

    product::update_fields(
        &txn,
        product_id,
        &name,
        subtitle.clone(),
        description.clone(),
        brand_id,
    )
    .await?
    .ok_or_else(|| ServiceError::StateChanged("商品不存在".to_owned()))?;

    audit::record(
        &txn,
        audit_ctx,
        "merchant.product.updated",
        "product",
        product_id,
        serde_json::json!({
            "shop_id": shop_id,
            "old_name": current.name,
            "new_name": name,
            "old_subtitle": current.subtitle,
            "new_subtitle": subtitle,
            "old_description": current.description,
            "new_description": description,
            "old_brand_id": current.brand_id,
            "new_brand_id": brand_id,
        }),
    )
    .await?;

    txn.commit().await?;
    get_product(db, shop_id, &product_id.to_string()).await
}

pub async fn replace_attributes(
    db: &DatabaseConnection,
    shop_id: Uuid,
    raw_product_id: &str,
    attributes: Vec<CreateProductAttributeInput>,
    audit_ctx: &AuditContext,
) -> Result<ProductDetail, ServiceError> {
    let product_id = parse_uuid(raw_product_id, "商品编号")?;
    let txn = db.begin().await?;

    let product = product::find_by_id_and_shop(&txn, product_id, shop_id)
        .await?
        .ok_or_else(|| ServiceError::StateChanged("商品不存在".to_owned()))?;
    ensure_not_archived(&product)?;

    let old_count = product_attribute_value::find_by_product(&txn, product.id)
        .await?
        .len();
    let rows = build_attributes(&txn, product.id, product.category_id, attributes).await?;
    let new_count = rows.len();
    product_attribute_value::delete_by_product(&txn, product.id).await?;
    product_attribute_value::create_many(&txn, rows).await?;

    audit::record(
        &txn,
        audit_ctx,
        "merchant.product.attributes_replaced",
        "product",
        product.id,
        serde_json::json!({
            "shop_id": shop_id,
            "old_count": old_count,
            "new_count": new_count,
        }),
    )
    .await?;

    txn.commit().await?;

    get_product(db, shop_id, &product_id.to_string()).await
}

pub async fn replace_images(
    db: &DatabaseConnection,
    media: &MediaStore,
    shop_id: Uuid,
    raw_product_id: &str,
    images: Vec<CreateProductImageInput>,
    audit_ctx: &AuditContext,
) -> Result<ProductDetail, ServiceError> {
    let product_id = parse_uuid(raw_product_id, "商品编号")?;
    let txn = db.begin().await?;

    let product = product::find_by_id_and_shop(&txn, product_id, shop_id)
        .await?
        .ok_or_else(|| ServiceError::StateChanged("商品不存在".to_owned()))?;
    ensure_not_archived(&product)?;

    let image_keys = images
        .iter()
        .map(|image| image.image_key.trim().to_owned())
        .filter(|key| !key.is_empty())
        .collect::<Vec<_>>();
    let sizes = media_upload::sizes_for_keys(&txn, &image_keys).await?;
    let new_images = build_images(shop_id, product.id, images, &sizes)?;
    let new_key_list = new_images
        .iter()
        .map(|image| image.image_key.clone())
        .collect::<Vec<_>>();
    let new_keys = new_key_list.iter().cloned().collect::<HashSet<_>>();
    let old_images = product_image::find_by_product(&txn, product.id).await?;
    let old_count = old_images.len();
    let new_count = new_key_list.len();

    product_image::delete_by_product(&txn, product.id).await?;
    product_image::create_many(&txn, new_images).await?;
    media_upload::consume_keys(&txn, &new_key_list).await?;

    audit::record(
        &txn,
        audit_ctx,
        "merchant.product.images_replaced",
        "product",
        product.id,
        serde_json::json!({
            "shop_id": shop_id,
            "old_count": old_count,
            "new_count": new_count,
        }),
    )
    .await?;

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
