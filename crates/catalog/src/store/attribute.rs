use sea_orm::ActiveValue::Set;
use sea_orm::sea_query::{Expr, ExprTrait, Func};
use sea_orm::{
    ActiveEnum, ActiveModelTrait, ColumnTrait, ConnectionTrait, EntityTrait, PaginatorTrait,
    QueryFilter, QueryOrder,
};
use uuid::Uuid;

use crate::model::attribute_definitions::{
    ActiveModel as DefinitionActiveModel, Column as DefinitionColumn, Model as DefinitionModel,
};
use crate::model::attribute_options::{
    ActiveModel as OptionActiveModel, Column as OptionColumn, Model as OptionModel,
};
use crate::model::prelude::{AttributeDefinitions, AttributeOptions, ProductAttributeValues};
use crate::model::product_attribute_values::Column as ProductAttributeValueColumn;
use crate::model::sea_orm_active_enums::AttributeInputType;
use crate::store::error::StoreError;

#[derive(Debug)]
pub struct NewDefinition {
    pub id: Uuid,
    pub category_id: Uuid,
    pub name: String,
    pub input_type: AttributeInputType,
    pub is_required: bool,
    pub sort_order: i32,
}

#[derive(Debug)]
pub struct NewOption {
    pub id: Uuid,
    pub attribute_id: Uuid,
    pub value: String,
    pub sort_order: i32,
}

pub async fn find_definitions_by_category<C: ConnectionTrait>(
    db: &C,
    category_id: Uuid,
) -> Result<Vec<DefinitionModel>, StoreError> {
    Ok(AttributeDefinitions::find()
        .filter(DefinitionColumn::CategoryId.eq(category_id))
        .order_by_asc(DefinitionColumn::SortOrder)
        .order_by_asc(DefinitionColumn::Name)
        .all(db)
        .await?)
}

pub async fn find_definition_by_id<C: ConnectionTrait>(
    db: &C,
    id: Uuid,
) -> Result<Option<DefinitionModel>, StoreError> {
    Ok(AttributeDefinitions::find_by_id(id).one(db).await?)
}

pub async fn find_definition_by_category_and_name<C: ConnectionTrait>(
    db: &C,
    category_id: Uuid,
    name: &str,
) -> Result<Option<DefinitionModel>, StoreError> {
    Ok(AttributeDefinitions::find()
        .filter(DefinitionColumn::CategoryId.eq(category_id))
        .filter(Func::lower(Expr::col(DefinitionColumn::Name)).eq(name.to_lowercase()))
        .one(db)
        .await?)
}

pub async fn create_definition<C: ConnectionTrait>(
    db: &C,
    data: NewDefinition,
) -> Result<DefinitionModel, StoreError> {
    Ok(DefinitionActiveModel {
        id: Set(data.id),
        category_id: Set(data.category_id),
        name: Set(data.name),
        input_type: Set(data.input_type),
        is_required: Set(data.is_required),
        sort_order: Set(data.sort_order),
        ..Default::default()
    }
    .insert(db)
    .await?)
}

pub async fn update_definition_fields<C: ConnectionTrait>(
    db: &C,
    id: Uuid,
    name: &str,
    input_type: AttributeInputType,
    is_required: bool,
    sort_order: i32,
) -> Result<Option<DefinitionModel>, StoreError> {
    let rows = AttributeDefinitions::update_many()
        .col_expr(DefinitionColumn::Name, Expr::value(name.to_owned()))
        .col_expr(
            DefinitionColumn::InputType,
            Expr::value(input_type.to_value()),
        )
        .col_expr(DefinitionColumn::IsRequired, Expr::value(is_required))
        .col_expr(DefinitionColumn::SortOrder, Expr::value(sort_order))
        .filter(DefinitionColumn::Id.eq(id))
        .exec_with_returning(db)
        .await?;

    Ok(rows.into_iter().next())
}

pub async fn delete_definition<C: ConnectionTrait>(db: &C, id: Uuid) -> Result<bool, StoreError> {
    let result = AttributeDefinitions::delete_many()
        .filter(DefinitionColumn::Id.eq(id))
        .exec(db)
        .await?;

    Ok(result.rows_affected > 0)
}

pub async fn find_options_by_attribute<C: ConnectionTrait>(
    db: &C,
    attribute_id: Uuid,
) -> Result<Vec<OptionModel>, StoreError> {
    Ok(AttributeOptions::find()
        .filter(OptionColumn::AttributeId.eq(attribute_id))
        .order_by_asc(OptionColumn::SortOrder)
        .order_by_asc(OptionColumn::Value)
        .all(db)
        .await?)
}

pub async fn find_options_by_attribute_ids<C: ConnectionTrait>(
    db: &C,
    attribute_ids: &[Uuid],
) -> Result<Vec<OptionModel>, StoreError> {
    if attribute_ids.is_empty() {
        return Ok(Vec::new());
    }
    Ok(AttributeOptions::find()
        .filter(OptionColumn::AttributeId.is_in(attribute_ids.iter().copied()))
        .order_by_asc(OptionColumn::SortOrder)
        .order_by_asc(OptionColumn::Value)
        .all(db)
        .await?)
}

pub async fn find_option_by_id<C: ConnectionTrait>(
    db: &C,
    id: Uuid,
) -> Result<Option<OptionModel>, StoreError> {
    Ok(AttributeOptions::find_by_id(id).one(db).await?)
}

pub async fn find_options_by_ids<C: ConnectionTrait>(
    db: &C,
    ids: &[Uuid],
) -> Result<Vec<OptionModel>, StoreError> {
    if ids.is_empty() {
        return Ok(Vec::new());
    }
    Ok(AttributeOptions::find()
        .filter(OptionColumn::Id.is_in(ids.iter().copied()))
        .all(db)
        .await?)
}

pub async fn find_option_by_attribute_and_value<C: ConnectionTrait>(
    db: &C,
    attribute_id: Uuid,
    value: &str,
) -> Result<Option<OptionModel>, StoreError> {
    Ok(AttributeOptions::find()
        .filter(OptionColumn::AttributeId.eq(attribute_id))
        .filter(Func::lower(Expr::col(OptionColumn::Value)).eq(value.to_lowercase()))
        .one(db)
        .await?)
}

pub async fn create_option<C: ConnectionTrait>(
    db: &C,
    data: NewOption,
) -> Result<OptionModel, StoreError> {
    Ok(OptionActiveModel {
        id: Set(data.id),
        attribute_id: Set(data.attribute_id),
        value: Set(data.value),
        sort_order: Set(data.sort_order),
        ..Default::default()
    }
    .insert(db)
    .await?)
}

pub async fn update_option_fields<C: ConnectionTrait>(
    db: &C,
    id: Uuid,
    value: &str,
    sort_order: i32,
) -> Result<Option<OptionModel>, StoreError> {
    let rows = AttributeOptions::update_many()
        .col_expr(OptionColumn::Value, Expr::value(value.to_owned()))
        .col_expr(OptionColumn::SortOrder, Expr::value(sort_order))
        .filter(OptionColumn::Id.eq(id))
        .exec_with_returning(db)
        .await?;

    Ok(rows.into_iter().next())
}

pub async fn delete_option<C: ConnectionTrait>(db: &C, id: Uuid) -> Result<bool, StoreError> {
    let result = AttributeOptions::delete_many()
        .filter(OptionColumn::Id.eq(id))
        .exec(db)
        .await?;

    Ok(result.rows_affected > 0)
}

pub async fn count_product_values_for_definition<C: ConnectionTrait>(
    db: &C,
    id: Uuid,
) -> Result<u64, StoreError> {
    Ok(ProductAttributeValues::find()
        .filter(ProductAttributeValueColumn::AttributeId.eq(id))
        .count(db)
        .await?)
}

pub async fn count_product_values_for_option<C: ConnectionTrait>(
    db: &C,
    id: Uuid,
) -> Result<u64, StoreError> {
    Ok(ProductAttributeValues::find()
        .filter(ProductAttributeValueColumn::OptionId.eq(id))
        .count(db)
        .await?)
}
