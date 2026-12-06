use std::collections::HashMap;

use sea_orm::{ConnectionTrait, DatabaseConnection, TransactionTrait};
use uuid::Uuid;

use crate::model::attribute_definitions::Model as DefinitionModel;
use crate::model::attribute_options::Model as OptionModel;
use crate::model::sea_orm_active_enums::AttributeInputType;
use crate::service::audit::{self, AuditContext};
use crate::service::error::ServiceError;
use crate::store::attribute::{self, NewDefinition, NewOption};
use crate::store::category;

const MAX_NAME_CHARS: usize = 64;
const MAX_VALUE_CHARS: usize = 64;

#[derive(Debug)]
pub struct AttributeItem {
    pub definition: DefinitionModel,
    pub options: Vec<OptionModel>,
}

#[derive(Debug)]
pub struct CreateAttributeInput {
    pub category_id: String,
    pub name: String,
    pub input_type: String,
    pub is_required: bool,
    pub sort_order: i32,
}

#[derive(Debug)]
pub struct UpdateAttributeInput {
    pub name: Option<String>,
    pub input_type: Option<String>,
    pub is_required: Option<bool>,
    pub sort_order: Option<i32>,
}

#[derive(Debug)]
pub struct CreateAttributeOptionInput {
    pub attribute_id: String,
    pub value: String,
    pub sort_order: i32,
}

#[derive(Debug)]
pub struct UpdateAttributeOptionInput {
    pub value: Option<String>,
    pub sort_order: Option<i32>,
}

pub async fn list_for_category(
    db: &DatabaseConnection,
    raw_category_id: &str,
) -> Result<Vec<AttributeItem>, ServiceError> {
    let category_id = parse_uuid(raw_category_id, "类目编号")?;
    category::find_by_id(db, category_id)
        .await?
        .ok_or_else(|| ServiceError::InvalidParams("类目不存在".to_owned()))?;

    let definitions = attribute::find_definitions_by_category(db, category_id).await?;
    let ids = definitions
        .iter()
        .map(|definition| definition.id)
        .collect::<Vec<_>>();
    let options = attribute::find_options_by_attribute_ids(db, &ids).await?;

    let mut options_by_attribute: HashMap<Uuid, Vec<OptionModel>> = HashMap::new();
    for option in options {
        options_by_attribute
            .entry(option.attribute_id)
            .or_default()
            .push(option);
    }

    Ok(definitions
        .into_iter()
        .map(|definition| AttributeItem {
            options: options_by_attribute
                .remove(&definition.id)
                .unwrap_or_default(),
            definition,
        })
        .collect())
}

pub async fn create(
    db: &DatabaseConnection,
    input: CreateAttributeInput,
    audit_ctx: &AuditContext,
) -> Result<AttributeItem, ServiceError> {
    let category_id = parse_uuid(&input.category_id, "类目编号")?;
    let txn = db.begin().await?;
    category::find_by_id(&txn, category_id)
        .await?
        .ok_or_else(|| ServiceError::InvalidParams("类目不存在".to_owned()))?;

    let name = normalize_name(&input.name)?;
    let input_type = parse_input_type(&input.input_type)?;
    if input.sort_order < 0 {
        return Err(invalid_sort_order());
    }

    if attribute::find_definition_by_category_and_name(&txn, category_id, &name)
        .await?
        .is_some()
    {
        return Err(ServiceError::Conflict("类目下已有同名参数".to_owned()));
    }

    let definition = attribute::create_definition(
        &txn,
        NewDefinition {
            id: Uuid::now_v7(),
            category_id,
            name: name.clone(),
            input_type: input_type.clone(),
            is_required: input.is_required,
            sort_order: input.sort_order,
        },
    )
    .await?;

    audit::record(
        &txn,
        audit_ctx,
        "operator.attribute.created",
        "attribute",
        definition.id,
        serde_json::json!({
            "category_id": category_id,
            "name": name,
            "input_type": input_type_text(&input_type),
            "is_required": input.is_required,
            "sort_order": input.sort_order,
        }),
    )
    .await?;

    txn.commit().await?;
    Ok(AttributeItem {
        definition,
        options: Vec::new(),
    })
}

pub async fn update(
    db: &DatabaseConnection,
    raw_id: &str,
    input: UpdateAttributeInput,
    audit_ctx: &AuditContext,
) -> Result<AttributeItem, ServiceError> {
    let id = parse_uuid(raw_id, "参数编号")?;
    let txn = db.begin().await?;
    let current = attribute::find_definition_by_id(&txn, id)
        .await?
        .ok_or_else(|| ServiceError::StateChanged("参数不存在".to_owned()))?;

    let name = match input.name {
        Some(raw) => normalize_name(&raw)?,
        None => current.name.clone(),
    };
    let input_type = match input.input_type {
        Some(raw) => parse_input_type(&raw)?,
        None => current.input_type.clone(),
    };
    let is_required = input.is_required.unwrap_or(current.is_required);
    let sort_order = input.sort_order.unwrap_or(current.sort_order);
    if sort_order < 0 {
        return Err(invalid_sort_order());
    }

    if name != current.name {
        if let Some(existing) =
            attribute::find_definition_by_category_and_name(&txn, current.category_id, &name)
                .await?
        {
            if existing.id != id {
                return Err(ServiceError::Conflict("类目下已有同名参数".to_owned()));
            }
        }
    }

    if input_type != current.input_type {
        if attribute::count_product_values_for_definition(&txn, id).await? > 0 {
            return Err(ServiceError::StateChanged(
                "参数已被商品使用，不能修改输入类型".to_owned(),
            ));
        }

        let options = attribute::find_options_by_attribute(&txn, id).await?;
        if !options.is_empty() && input_type != AttributeInputType::Select {
            return Err(ServiceError::StateChanged(
                "请先删除参数选项，再修改输入类型".to_owned(),
            ));
        }
    }

    attribute::update_definition_fields(
        &txn,
        id,
        &name,
        input_type.clone(),
        is_required,
        sort_order,
    )
    .await?
    .ok_or_else(|| ServiceError::StateChanged("参数不存在".to_owned()))?;

    let item = get_item(&txn, id).await?;
    audit::record(
        &txn,
        audit_ctx,
        "operator.attribute.updated",
        "attribute",
        id,
        serde_json::json!({
            "category_id": current.category_id,
            "old_name": current.name,
            "new_name": name,
            "old_input_type": input_type_text(&current.input_type),
            "new_input_type": input_type_text(&input_type),
            "old_is_required": current.is_required,
            "new_is_required": is_required,
            "old_sort_order": current.sort_order,
            "new_sort_order": sort_order,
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
    let id = parse_uuid(raw_id, "参数编号")?;
    let txn = db.begin().await?;
    let current = attribute::find_definition_by_id(&txn, id)
        .await?
        .ok_or_else(|| ServiceError::StateChanged("参数不存在".to_owned()))?;

    if attribute::count_product_values_for_definition(&txn, id).await? > 0 {
        return Err(ServiceError::StateChanged(
            "参数已被商品使用，不能删除".to_owned(),
        ));
    }

    attribute::delete_definition(&txn, id).await?;
    audit::record(
        &txn,
        audit_ctx,
        "operator.attribute.deleted",
        "attribute",
        id,
        serde_json::json!({
            "category_id": current.category_id,
            "name": current.name,
            "input_type": input_type_text(&current.input_type),
            "is_required": current.is_required,
            "sort_order": current.sort_order,
        }),
    )
    .await?;

    txn.commit().await?;
    Ok(())
}

pub async fn create_option(
    db: &DatabaseConnection,
    input: CreateAttributeOptionInput,
    audit_ctx: &AuditContext,
) -> Result<OptionModel, ServiceError> {
    let attribute_id = parse_uuid(&input.attribute_id, "参数编号")?;
    let txn = db.begin().await?;
    let definition = attribute::find_definition_by_id(&txn, attribute_id)
        .await?
        .ok_or_else(|| ServiceError::StateChanged("参数不存在".to_owned()))?;

    if definition.input_type != AttributeInputType::Select {
        return Err(ServiceError::InvalidParams(
            "只有 select 参数可以添加选项".to_owned(),
        ));
    }

    let value = normalize_value(&input.value)?;
    if input.sort_order < 0 {
        return Err(invalid_sort_order());
    }

    if attribute::find_option_by_attribute_and_value(&txn, attribute_id, &value)
        .await?
        .is_some()
    {
        return Err(ServiceError::Conflict("参数选项已存在".to_owned()));
    }

    let created = attribute::create_option(
        &txn,
        NewOption {
            id: Uuid::now_v7(),
            attribute_id,
            value: value.clone(),
            sort_order: input.sort_order,
        },
    )
    .await?;

    audit::record(
        &txn,
        audit_ctx,
        "operator.attribute_option.created",
        "attribute_option",
        created.id,
        serde_json::json!({
            "attribute_id": attribute_id,
            "value": value,
            "sort_order": input.sort_order,
        }),
    )
    .await?;

    txn.commit().await?;
    Ok(created)
}

pub async fn update_option(
    db: &DatabaseConnection,
    raw_id: &str,
    input: UpdateAttributeOptionInput,
    audit_ctx: &AuditContext,
) -> Result<OptionModel, ServiceError> {
    let id = parse_uuid(raw_id, "选项编号")?;
    let txn = db.begin().await?;
    let current = attribute::find_option_by_id(&txn, id)
        .await?
        .ok_or_else(|| ServiceError::StateChanged("参数选项不存在".to_owned()))?;

    let value = match input.value {
        Some(raw) => normalize_value(&raw)?,
        None => current.value.clone(),
    };
    let sort_order = input.sort_order.unwrap_or(current.sort_order);
    if sort_order < 0 {
        return Err(invalid_sort_order());
    }

    if value != current.value {
        if let Some(existing) =
            attribute::find_option_by_attribute_and_value(&txn, current.attribute_id, &value)
                .await?
        {
            if existing.id != id {
                return Err(ServiceError::Conflict("参数选项已存在".to_owned()));
            }
        }
    }

    let updated = attribute::update_option_fields(&txn, id, &value, sort_order)
        .await?
        .ok_or_else(|| ServiceError::StateChanged("参数选项不存在".to_owned()))?;

    audit::record(
        &txn,
        audit_ctx,
        "operator.attribute_option.updated",
        "attribute_option",
        id,
        serde_json::json!({
            "attribute_id": current.attribute_id,
            "old_value": current.value,
            "new_value": value,
            "old_sort_order": current.sort_order,
            "new_sort_order": sort_order,
        }),
    )
    .await?;

    txn.commit().await?;
    Ok(updated)
}

pub async fn delete_option(
    db: &DatabaseConnection,
    raw_id: &str,
    audit_ctx: &AuditContext,
) -> Result<(), ServiceError> {
    let id = parse_uuid(raw_id, "选项编号")?;
    let txn = db.begin().await?;
    let current = attribute::find_option_by_id(&txn, id)
        .await?
        .ok_or_else(|| ServiceError::StateChanged("参数选项不存在".to_owned()))?;

    if attribute::count_product_values_for_option(&txn, id).await? > 0 {
        return Err(ServiceError::StateChanged(
            "参数选项已被商品使用，不能删除".to_owned(),
        ));
    }

    attribute::delete_option(&txn, id).await?;
    audit::record(
        &txn,
        audit_ctx,
        "operator.attribute_option.deleted",
        "attribute_option",
        id,
        serde_json::json!({
            "attribute_id": current.attribute_id,
            "value": current.value,
            "sort_order": current.sort_order,
        }),
    )
    .await?;

    txn.commit().await?;
    Ok(())
}

async fn get_item<C: ConnectionTrait>(db: &C, id: Uuid) -> Result<AttributeItem, ServiceError> {
    let definition = attribute::find_definition_by_id(db, id)
        .await?
        .ok_or_else(|| ServiceError::StateChanged("参数不存在".to_owned()))?;
    let options = attribute::find_options_by_attribute(db, id).await?;
    Ok(AttributeItem {
        definition,
        options,
    })
}

fn normalize_name(raw: &str) -> Result<String, ServiceError> {
    let name = raw.trim();
    if name.is_empty() {
        return Err(ServiceError::InvalidParams("参数名不能为空".to_owned()));
    }
    if name.chars().count() > MAX_NAME_CHARS {
        return Err(ServiceError::InvalidParams(format!(
            "参数名不能超过 {MAX_NAME_CHARS} 个字符"
        )));
    }
    Ok(name.to_owned())
}

fn normalize_value(raw: &str) -> Result<String, ServiceError> {
    let value = raw.trim();
    if value.is_empty() {
        return Err(ServiceError::InvalidParams("选项值不能为空".to_owned()));
    }
    if value.chars().count() > MAX_VALUE_CHARS {
        return Err(ServiceError::InvalidParams(format!(
            "选项值不能超过 {MAX_VALUE_CHARS} 个字符"
        )));
    }
    Ok(value.to_owned())
}

fn parse_input_type(raw: &str) -> Result<AttributeInputType, ServiceError> {
    match raw {
        "text" => Ok(AttributeInputType::Text),
        "number" => Ok(AttributeInputType::Number),
        "select" => Ok(AttributeInputType::Select),
        _ => Err(ServiceError::InvalidParams("输入类型不正确".to_owned())),
    }
}

fn parse_uuid(raw: &str, label: &str) -> Result<Uuid, ServiceError> {
    Uuid::parse_str(raw.trim())
        .map_err(|_| ServiceError::InvalidParams(format!("{label}格式不正确")))
}

fn invalid_sort_order() -> ServiceError {
    ServiceError::InvalidParams("排序值不能为负".to_owned())
}

fn input_type_text(input_type: &AttributeInputType) -> &'static str {
    match input_type {
        AttributeInputType::Text => "text",
        AttributeInputType::Number => "number",
        AttributeInputType::Select => "select",
    }
}
