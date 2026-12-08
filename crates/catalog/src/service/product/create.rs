use sea_orm::{DatabaseConnection, TransactionTrait};
use uuid::Uuid;

use crate::model::products::Model;
use crate::model::sea_orm_active_enums::ProductStatus;
use crate::service::audit::{self, AuditContext};
use crate::service::error::ServiceError;
use crate::service::media_upload;
use crate::store::product::{self, NewProduct};
use crate::store::{product_attribute_value, product_image, product_sku, sku_spec_value};

use super::build::{build_attributes, build_images, build_skus};
use super::support::{normalize_name, normalize_optional, normalize_subtitle};
use super::types::CreateProductInput;
use super::validate::{validate_brand, validate_category};

pub async fn create_product(
    db: &DatabaseConnection,
    shop_id: Uuid,
    input: CreateProductInput,
    audit_ctx: &AuditContext,
) -> Result<Model, ServiceError> {
    let txn = db.begin().await?;

    let category_id = validate_category(&txn, &input.category_id).await?;
    let brand_id = validate_brand(&txn, input.brand_id).await?;
    let name = normalize_name(&input.name)?;
    let subtitle = normalize_subtitle(input.subtitle)?;
    let description = normalize_optional(input.description);

    let product_id = Uuid::now_v7();
    let image_keys = input
        .images
        .iter()
        .map(|image| image.image_key.trim().to_owned())
        .filter(|key| !key.is_empty())
        .collect::<Vec<_>>();
    let sizes = media_upload::sizes_for_keys(&txn, &image_keys).await?;
    let images = build_images(shop_id, product_id, input.images, &sizes)?;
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

    let sku_count = sku_insert.skus.len();
    let attribute_count = attributes.len();
    product_image::create_many(&txn, images).await?;
    media_upload::consume_keys(&txn, &image_keys).await?;
    product_sku::create_many(&txn, sku_insert.skus).await?;
    sku_spec_value::create_many(&txn, sku_insert.spec_values).await?;
    product_attribute_value::create_many(&txn, attributes).await?;

    audit::record(
        &txn,
        audit_ctx,
        "merchant.product.created",
        "product",
        product.id,
        serde_json::json!({
            "shop_id": shop_id,
            "name": &product.name,
            "status": "draft",
            "image_count": image_keys.len(),
            "sku_count": sku_count,
            "attribute_count": attribute_count,
        }),
    )
    .await?;

    txn.commit().await?;
    Ok(product)
}
