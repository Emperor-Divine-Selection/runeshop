use std::collections::{HashMap, HashSet};

use sea_orm::ConnectionTrait;
use uuid::Uuid;

use crate::model::sea_orm_active_enums::{AttributeInputType, SkuStatus};
use crate::service::error::ServiceError;
use crate::store::product_attribute_value::NewProductAttributeValue;
use crate::store::product_image::NewProductImage;
use crate::store::product_sku::NewProductSku;
use crate::store::sku_spec_value::NewSkuSpecValue;
use crate::store::{attribute, spec_value};

use super::support::{make_signature, normalize_optional, parse_number, parse_uuid};
use super::types::{CreateProductAttributeInput, CreateProductImageInput, CreateProductSkuInput};
use super::{MAX_IMAGE_KEY_CHARS, MAX_SKU_CODE_CHARS};

pub fn build_images(
    shop_id: Uuid,
    product_id: Uuid,
    inputs: Vec<CreateProductImageInput>,
    sizes: &HashMap<String, i64>,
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
            size_bytes: sizes.get(image_key).copied().unwrap_or(0),
        });
    }

    Ok(images)
}

pub struct ParsedSku {
    pub sku_code: Option<String>,
    pub spec_value_ids: Vec<Uuid>,
    pub price_cents: i32,
    pub original_price_cents: Option<i32>,
}

pub struct SkuInsert {
    pub skus: Vec<NewProductSku>,
    pub spec_values: Vec<NewSkuSpecValue>,
}

pub fn parse_sku_inputs(
    inputs: Vec<CreateProductSkuInput>,
) -> Result<Vec<ParsedSku>, ServiceError> {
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

pub async fn build_skus<C: ConnectionTrait>(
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

pub struct ParsedAttribute {
    attribute_id: Uuid,
    option_id: Option<Uuid>,
    value_text: Option<String>,
}

pub fn parse_attribute_inputs(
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

pub async fn build_attributes<C: ConnectionTrait>(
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
