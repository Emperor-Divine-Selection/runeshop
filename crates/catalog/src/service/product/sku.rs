use std::collections::{HashMap, HashSet};

use sea_orm::{DatabaseConnection, TransactionTrait};
use uuid::Uuid;

use crate::model::sea_orm_active_enums::SkuStatus;
use crate::service::audit::{self, AuditContext};
use crate::service::error::ServiceError;
use crate::store::product;
use crate::store::product_sku::{self, NewProductSku};
use crate::store::sku_spec_value::{self, NewSkuSpecValue};
use crate::store::spec_value;

use super::MAX_SKU_CODE_CHARS;
use super::build::parse_sku_inputs;
use super::read::get_product;
use super::support::{ensure_not_archived, make_signature, normalize_optional, parse_uuid};
use super::types::{CreateProductSkuInput, ProductDetail, UpdateSkuInput, UpdateSkuPriceInput};

pub async fn add_sku(
    db: &DatabaseConnection,
    shop_id: Uuid,
    raw_product_id: &str,
    input: CreateProductSkuInput,
    audit_ctx: &AuditContext,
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
    let sku_code = parsed.sku_code.clone();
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

    audit::record(
        &txn,
        audit_ctx,
        "merchant.sku.created",
        "sku",
        sku_id,
        serde_json::json!({
            "shop_id": shop_id,
            "product_id": product.id,
            "sku_code": sku_code,
            "price_cents": parsed.price_cents,
            "original_price_cents": parsed.original_price_cents,
        }),
    )
    .await?;

    txn.commit().await?;

    get_product(db, shop_id, &product_id.to_string()).await
}

pub async fn update_sku(
    db: &DatabaseConnection,
    shop_id: Uuid,
    raw_sku_id: &str,
    input: UpdateSkuInput,
    audit_ctx: &AuditContext,
) -> Result<ProductDetail, ServiceError> {
    let sku_id = parse_uuid(raw_sku_id, "SKU 编号")?;
    let txn = db.begin().await?;
    let sku = product_sku::find_by_id(&txn, sku_id)
        .await?
        .ok_or_else(|| ServiceError::StateChanged("SKU 不存在".to_owned()))?;
    let product = product::find_by_id_and_shop(&txn, sku.product_id, shop_id)
        .await?
        .ok_or_else(|| ServiceError::StateChanged("商品不存在".to_owned()))?;
    ensure_not_archived(&product)?;

    let old_code = sku.sku_code.clone();
    let old_status = sku.status.clone();
    let sku_code = match input.sku_code {
        Some(raw) => {
            let code = normalize_optional(Some(raw));
            if let Some(code) = &code {
                if code.chars().count() > MAX_SKU_CODE_CHARS {
                    return Err(ServiceError::InvalidParams(format!(
                        "SKU 编码不能超过 {MAX_SKU_CODE_CHARS} 个字符"
                    )));
                }
                let existing = product_sku::find_by_product(&txn, product.id, None).await?;
                if existing.iter().any(|item| {
                    item.id != sku_id && item.sku_code.as_deref() == Some(code.as_str())
                }) {
                    return Err(ServiceError::InvalidParams("SKU 编码重复".to_owned()));
                }
            }
            code
        }
        None => old_code.clone(),
    };

    let status = match input.status {
        Some(raw) => match raw.as_str() {
            "on_sale" => SkuStatus::OnSale,
            "off_shelf" => SkuStatus::OffShelf,
            _ => {
                return Err(ServiceError::InvalidParams("SKU 状态值不正确".to_owned()));
            }
        },
        None => old_status.clone(),
    };

    product_sku::update_fields(&txn, sku_id, sku_code.clone(), status.clone())
        .await?
        .ok_or_else(|| ServiceError::StateChanged("SKU 不存在".to_owned()))?;

    if old_code != sku_code || old_status != status {
        audit::record(
            &txn,
            audit_ctx,
            "merchant.sku.updated",
            "sku",
            sku_id,
            serde_json::json!({
                "shop_id": shop_id,
                "product_id": product.id,
                "old_sku_code": old_code,
                "new_sku_code": sku_code,
                "old_status": sku_status_label(&old_status),
                "new_status": sku_status_label(&status),
            }),
        )
        .await?;
    }

    txn.commit().await?;
    get_product(db, shop_id, &product.id.to_string()).await
}

pub async fn update_sku_price(
    db: &DatabaseConnection,
    shop_id: Uuid,
    raw_sku_id: &str,
    input: UpdateSkuPriceInput,
    audit_ctx: &AuditContext,
) -> Result<ProductDetail, ServiceError> {
    let sku_id = parse_uuid(raw_sku_id, "SKU 编号")?;
    let txn = db.begin().await?;
    let sku = product_sku::find_by_id(&txn, sku_id)
        .await?
        .ok_or_else(|| ServiceError::StateChanged("SKU 不存在".to_owned()))?;
    let product = product::find_by_id_and_shop(&txn, sku.product_id, shop_id)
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

    let changed =
        price_cents != sku.price_cents || original_price_cents != sku.original_price_cents;
    product_sku::update_price_fields(&txn, sku_id, price_cents, original_price_cents)
        .await?
        .ok_or_else(|| ServiceError::StateChanged("SKU 不存在".to_owned()))?;

    if changed {
        audit::record(
            &txn,
            audit_ctx,
            "merchant.sku.price_updated",
            "sku",
            sku_id,
            serde_json::json!({
                "shop_id": shop_id,
                "product_id": product.id,
                "sku_code": sku.sku_code,
                "old_price_cents": sku.price_cents,
                "new_price_cents": price_cents,
                "old_original_price_cents": sku.original_price_cents,
                "new_original_price_cents": original_price_cents,
            }),
        )
        .await?;
    }

    txn.commit().await?;
    get_product(db, shop_id, &product.id.to_string()).await
}

pub async fn delete_sku(
    db: &DatabaseConnection,
    shop_id: Uuid,
    raw_sku_id: &str,
    audit_ctx: &AuditContext,
) -> Result<ProductDetail, ServiceError> {
    let sku_id = parse_uuid(raw_sku_id, "SKU 编号")?;
    let txn = db.begin().await?;
    let sku = product_sku::find_by_id(&txn, sku_id)
        .await?
        .ok_or_else(|| ServiceError::StateChanged("SKU 不存在".to_owned()))?;
    let product = product::find_by_id_and_shop(&txn, sku.product_id, shop_id)
        .await?
        .ok_or_else(|| ServiceError::StateChanged("商品不存在".to_owned()))?;
    ensure_not_archived(&product)?;

    if product_sku::count_by_product(&txn, product.id).await? <= 1 {
        return Err(ServiceError::StateChanged("至少保留一个 SKU".to_owned()));
    }

    product_sku::delete(&txn, sku_id).await?;
    audit::record(
        &txn,
        audit_ctx,
        "merchant.sku.deleted",
        "sku",
        sku_id,
        serde_json::json!({
            "shop_id": shop_id,
            "product_id": product.id,
            "sku_code": sku.sku_code,
            "price_cents": sku.price_cents,
            "status": sku_status_label(&sku.status),
        }),
    )
    .await?;

    txn.commit().await?;
    get_product(db, shop_id, &product.id.to_string()).await
}

fn sku_status_label(status: &SkuStatus) -> &'static str {
    match status {
        SkuStatus::OnSale => "on_sale",
        SkuStatus::OffShelf => "off_shelf",
    }
}
