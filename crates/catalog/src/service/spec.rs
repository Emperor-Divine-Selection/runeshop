use std::collections::HashMap;

use sea_orm::DatabaseConnection;
use uuid::Uuid;

use crate::model::spec_groups::Model as SpecGroupModel;
use crate::model::spec_values::Model as SpecValueModel;
use crate::service::error::ServiceError;
use crate::store::spec_group::{self, NewSpecGroup};
use crate::store::spec_value::{self, NewSpecValue};

const MAX_GROUP_NAME_CHARS: usize = 32;
const MAX_VALUE_CHARS: usize = 64;

#[derive(Debug)]
pub struct SpecGroupItem {
    pub group: SpecGroupModel,
    pub values: Vec<SpecValueModel>,
}

#[derive(Debug)]
pub struct CreateSpecGroupInput {
    pub name: String,
    pub sort_order: i32,
}

#[derive(Debug)]
pub struct UpdateSpecGroupInput {
    pub name: Option<String>,
    pub sort_order: Option<i32>,
}

#[derive(Debug)]
pub struct CreateSpecValueInput {
    pub group_id: String,
    pub value: String,
    pub sort_order: i32,
}

#[derive(Debug)]
pub struct UpdateSpecValueInput {
    pub value: Option<String>,
    pub sort_order: Option<i32>,
}

pub async fn list(db: &DatabaseConnection) -> Result<Vec<SpecGroupItem>, ServiceError> {
    let groups = spec_group::find_all(db).await?;
    let values = spec_value::find_all(db).await?;
    let mut values_by_group: HashMap<Uuid, Vec<SpecValueModel>> = HashMap::new();

    for value in values {
        values_by_group
            .entry(value.spec_group_id)
            .or_default()
            .push(value);
    }

    Ok(groups
        .into_iter()
        .map(|group| SpecGroupItem {
            values: values_by_group.remove(&group.id).unwrap_or_default(),
            group,
        })
        .collect())
}

pub async fn create_group(
    db: &DatabaseConnection,
    input: CreateSpecGroupInput,
) -> Result<SpecGroupItem, ServiceError> {
    let name = normalize_group_name(&input.name)?;
    if input.sort_order < 0 {
        return Err(invalid_sort_order());
    }

    if spec_group::find_by_name(db, &name).await?.is_some() {
        return Err(ServiceError::Conflict("规格组已存在".to_owned()));
    }

    let group = spec_group::create(
        db,
        NewSpecGroup {
            id: Uuid::now_v7(),
            name,
            sort_order: input.sort_order,
        },
    )
    .await?;

    Ok(SpecGroupItem {
        group,
        values: Vec::new(),
    })
}

pub async fn update_group(
    db: &DatabaseConnection,
    raw_id: &str,
    input: UpdateSpecGroupInput,
) -> Result<SpecGroupItem, ServiceError> {
    let id = parse_uuid(raw_id, "规格组编号")?;
    let current = spec_group::find_by_id(db, id)
        .await?
        .ok_or_else(|| ServiceError::StateChanged("规格组不存在".to_owned()))?;

    let name = match input.name {
        Some(raw) => normalize_group_name(&raw)?,
        None => current.name.clone(),
    };
    let sort_order = input.sort_order.unwrap_or(current.sort_order);
    if sort_order < 0 {
        return Err(invalid_sort_order());
    }

    if name != current.name {
        if let Some(existing) = spec_group::find_by_name(db, &name).await? {
            if existing.id != id {
                return Err(ServiceError::Conflict("规格组已存在".to_owned()));
            }
        }
    }

    let group = spec_group::update_fields(db, id, &name, sort_order)
        .await?
        .ok_or_else(|| ServiceError::StateChanged("规格组不存在".to_owned()))?;

    get_group_item(db, group.id).await
}

pub async fn delete_group(db: &DatabaseConnection, raw_id: &str) -> Result<(), ServiceError> {
    let id = parse_uuid(raw_id, "规格组编号")?;
    spec_group::find_by_id(db, id)
        .await?
        .ok_or_else(|| ServiceError::StateChanged("规格组不存在".to_owned()))?;

    let values = spec_value::find_by_group(db, id).await?;
    let value_ids = values.iter().map(|value| value.id).collect::<Vec<_>>();
    if spec_value::count_usage_by_value_ids(db, &value_ids).await? > 0 {
        return Err(ServiceError::StateChanged(
            "规格组里的值已被 SKU 使用，不能删除".to_owned(),
        ));
    }

    spec_group::delete(db, id).await?;
    Ok(())
}

pub async fn create_value(
    db: &DatabaseConnection,
    input: CreateSpecValueInput,
) -> Result<SpecValueModel, ServiceError> {
    let group_id = parse_uuid(&input.group_id, "规格组编号")?;
    spec_group::find_by_id(db, group_id)
        .await?
        .ok_or_else(|| ServiceError::StateChanged("规格组不存在".to_owned()))?;

    let value = normalize_value(&input.value)?;
    if input.sort_order < 0 {
        return Err(invalid_sort_order());
    }

    if spec_value::find_by_group_and_value(db, group_id, &value)
        .await?
        .is_some()
    {
        return Err(ServiceError::Conflict("规格值已存在".to_owned()));
    }

    Ok(spec_value::create(
        db,
        NewSpecValue {
            id: Uuid::now_v7(),
            spec_group_id: group_id,
            value,
            sort_order: input.sort_order,
        },
    )
    .await?)
}

pub async fn update_value(
    db: &DatabaseConnection,
    raw_id: &str,
    input: UpdateSpecValueInput,
) -> Result<SpecValueModel, ServiceError> {
    let id = parse_uuid(raw_id, "规格值编号")?;
    let current = spec_value::find_by_id(db, id)
        .await?
        .ok_or_else(|| ServiceError::StateChanged("规格值不存在".to_owned()))?;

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
            spec_value::find_by_group_and_value(db, current.spec_group_id, &value).await?
        {
            if existing.id != id {
                return Err(ServiceError::Conflict("规格值已存在".to_owned()));
            }
        }
    }

    spec_value::update_fields(db, id, &value, sort_order)
        .await?
        .ok_or_else(|| ServiceError::StateChanged("规格值不存在".to_owned()))
}

pub async fn delete_value(db: &DatabaseConnection, raw_id: &str) -> Result<(), ServiceError> {
    let id = parse_uuid(raw_id, "规格值编号")?;
    spec_value::find_by_id(db, id)
        .await?
        .ok_or_else(|| ServiceError::StateChanged("规格值不存在".to_owned()))?;

    if spec_value::count_usage(db, id).await? > 0 {
        return Err(ServiceError::StateChanged(
            "规格值已被 SKU 使用，不能删除".to_owned(),
        ));
    }

    spec_value::delete(db, id).await?;
    Ok(())
}

async fn get_group_item(db: &DatabaseConnection, id: Uuid) -> Result<SpecGroupItem, ServiceError> {
    let group = spec_group::find_by_id(db, id)
        .await?
        .ok_or_else(|| ServiceError::StateChanged("规格组不存在".to_owned()))?;
    let values = spec_value::find_by_group(db, group.id).await?;
    Ok(SpecGroupItem { group, values })
}

fn normalize_group_name(raw: &str) -> Result<String, ServiceError> {
    let name = raw.trim();
    if name.is_empty() {
        return Err(ServiceError::InvalidParams("规格组名不能为空".to_owned()));
    }
    if name.chars().count() > MAX_GROUP_NAME_CHARS {
        return Err(ServiceError::InvalidParams(format!(
            "规格组名不能超过 {MAX_GROUP_NAME_CHARS} 个字符"
        )));
    }
    Ok(name.to_owned())
}

fn normalize_value(raw: &str) -> Result<String, ServiceError> {
    let value = raw.trim();
    if value.is_empty() {
        return Err(ServiceError::InvalidParams("规格值不能为空".to_owned()));
    }
    if value.chars().count() > MAX_VALUE_CHARS {
        return Err(ServiceError::InvalidParams(format!(
            "规格值不能超过 {MAX_VALUE_CHARS} 个字符"
        )));
    }
    Ok(value.to_owned())
}

fn parse_uuid(raw: &str, label: &str) -> Result<Uuid, ServiceError> {
    Uuid::parse_str(raw.trim())
        .map_err(|_| ServiceError::InvalidParams(format!("{label}格式不正确")))
}

fn invalid_sort_order() -> ServiceError {
    ServiceError::InvalidParams("排序值不能为负".to_owned())
}
