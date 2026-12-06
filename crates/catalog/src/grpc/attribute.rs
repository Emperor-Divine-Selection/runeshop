use tonic::{Request, Response, Status};

use super::common::{audit_context, ok_status, to_business_status, to_transport_status};
use super::{
    AttributeItem, AttributeOptionItem, CreateAttributeOptionRequest,
    CreateAttributeOptionResponse, CreateAttributeRequest, CreateAttributeResponse,
    DeleteAttributeOptionRequest, DeleteAttributeOptionResponse, DeleteAttributeRequest,
    DeleteAttributeResponse, ListAttributesRequest, ListAttributesResponse,
    UpdateAttributeOptionRequest, UpdateAttributeOptionResponse, UpdateAttributeRequest,
    UpdateAttributeResponse,
};
use crate::model::attribute_options::Model as OptionModel;
use crate::model::sea_orm_active_enums::AttributeInputType;
use crate::service::attribute::{
    self as attribute_service, AttributeItem as AttributeItemData, CreateAttributeInput,
    CreateAttributeOptionInput, UpdateAttributeInput, UpdateAttributeOptionInput,
};
use crate::state::CatalogState;

pub async fn list_attributes(
    state: &CatalogState,
    request: Request<ListAttributesRequest>,
) -> Result<Response<ListAttributesResponse>, Status> {
    let input = request.into_inner();
    let result = attribute_service::list_for_category(&state.db, &input.category_id).await;

    match result {
        Ok(items) => Ok(Response::new(ListAttributesResponse {
            status: Some(ok_status()),
            attributes: items.into_iter().map(to_attribute_item).collect(),
        })),
        Err(err) => match to_business_status(&err) {
            Some(status) => Ok(Response::new(ListAttributesResponse {
                status: Some(status),
                ..Default::default()
            })),
            None => Err(to_transport_status(err)),
        },
    }
}

pub async fn create_attribute(
    state: &CatalogState,
    request: Request<CreateAttributeRequest>,
) -> Result<Response<CreateAttributeResponse>, Status> {
    let audit_ctx = audit_context(request.metadata())?;
    let input = request.into_inner();
    let result = attribute_service::create(
        &state.db,
        CreateAttributeInput {
            category_id: input.category_id,
            name: input.name,
            input_type: input.input_type,
            is_required: input.is_required,
            sort_order: input.sort_order,
        },
        &audit_ctx,
    )
    .await;

    match result {
        Ok(item) => Ok(Response::new(CreateAttributeResponse {
            status: Some(ok_status()),
            attribute: Some(to_attribute_item(item)),
        })),
        Err(err) => match to_business_status(&err) {
            Some(status) => Ok(Response::new(CreateAttributeResponse {
                status: Some(status),
                ..Default::default()
            })),
            None => Err(to_transport_status(err)),
        },
    }
}

pub async fn update_attribute(
    state: &CatalogState,
    request: Request<UpdateAttributeRequest>,
) -> Result<Response<UpdateAttributeResponse>, Status> {
    let audit_ctx = audit_context(request.metadata())?;
    let input = request.into_inner();
    let result = attribute_service::update(
        &state.db,
        &input.attribute_id,
        UpdateAttributeInput {
            name: input.name,
            input_type: input.input_type,
            is_required: input.is_required,
            sort_order: input.sort_order,
        },
        &audit_ctx,
    )
    .await;

    match result {
        Ok(item) => Ok(Response::new(UpdateAttributeResponse {
            status: Some(ok_status()),
            attribute: Some(to_attribute_item(item)),
        })),
        Err(err) => match to_business_status(&err) {
            Some(status) => Ok(Response::new(UpdateAttributeResponse {
                status: Some(status),
                ..Default::default()
            })),
            None => Err(to_transport_status(err)),
        },
    }
}

pub async fn delete_attribute(
    state: &CatalogState,
    request: Request<DeleteAttributeRequest>,
) -> Result<Response<DeleteAttributeResponse>, Status> {
    let audit_ctx = audit_context(request.metadata())?;
    let input = request.into_inner();
    let result = attribute_service::delete(&state.db, &input.attribute_id, &audit_ctx).await;

    match result {
        Ok(()) => Ok(Response::new(DeleteAttributeResponse {
            status: Some(ok_status()),
        })),
        Err(err) => match to_business_status(&err) {
            Some(status) => Ok(Response::new(DeleteAttributeResponse {
                status: Some(status),
            })),
            None => Err(to_transport_status(err)),
        },
    }
}

pub async fn create_attribute_option(
    state: &CatalogState,
    request: Request<CreateAttributeOptionRequest>,
) -> Result<Response<CreateAttributeOptionResponse>, Status> {
    let audit_ctx = audit_context(request.metadata())?;
    let input = request.into_inner();
    let result = attribute_service::create_option(
        &state.db,
        CreateAttributeOptionInput {
            attribute_id: input.attribute_id,
            value: input.value,
            sort_order: input.sort_order,
        },
        &audit_ctx,
    )
    .await;

    match result {
        Ok(option) => Ok(Response::new(CreateAttributeOptionResponse {
            status: Some(ok_status()),
            option: Some(to_option_item(option)),
        })),
        Err(err) => match to_business_status(&err) {
            Some(status) => Ok(Response::new(CreateAttributeOptionResponse {
                status: Some(status),
                ..Default::default()
            })),
            None => Err(to_transport_status(err)),
        },
    }
}

pub async fn update_attribute_option(
    state: &CatalogState,
    request: Request<UpdateAttributeOptionRequest>,
) -> Result<Response<UpdateAttributeOptionResponse>, Status> {
    let audit_ctx = audit_context(request.metadata())?;
    let input = request.into_inner();
    let result = attribute_service::update_option(
        &state.db,
        &input.option_id,
        UpdateAttributeOptionInput {
            value: input.value,
            sort_order: input.sort_order,
        },
        &audit_ctx,
    )
    .await;

    match result {
        Ok(option) => Ok(Response::new(UpdateAttributeOptionResponse {
            status: Some(ok_status()),
            option: Some(to_option_item(option)),
        })),
        Err(err) => match to_business_status(&err) {
            Some(status) => Ok(Response::new(UpdateAttributeOptionResponse {
                status: Some(status),
                ..Default::default()
            })),
            None => Err(to_transport_status(err)),
        },
    }
}

pub async fn delete_attribute_option(
    state: &CatalogState,
    request: Request<DeleteAttributeOptionRequest>,
) -> Result<Response<DeleteAttributeOptionResponse>, Status> {
    let audit_ctx = audit_context(request.metadata())?;
    let input = request.into_inner();
    let result = attribute_service::delete_option(&state.db, &input.option_id, &audit_ctx).await;

    match result {
        Ok(()) => Ok(Response::new(DeleteAttributeOptionResponse {
            status: Some(ok_status()),
        })),
        Err(err) => match to_business_status(&err) {
            Some(status) => Ok(Response::new(DeleteAttributeOptionResponse {
                status: Some(status),
            })),
            None => Err(to_transport_status(err)),
        },
    }
}

fn to_attribute_item(item: AttributeItemData) -> AttributeItem {
    AttributeItem {
        id: item.definition.id.to_string(),
        category_id: item.definition.category_id.to_string(),
        name: item.definition.name,
        input_type: input_type_label(item.definition.input_type).to_owned(),
        is_required: item.definition.is_required,
        sort_order: item.definition.sort_order,
        options: item.options.into_iter().map(to_option_item).collect(),
        created_at: item.definition.created_at.to_rfc3339(),
        updated_at: item.definition.updated_at.to_rfc3339(),
    }
}

fn to_option_item(option: OptionModel) -> AttributeOptionItem {
    AttributeOptionItem {
        id: option.id.to_string(),
        attribute_id: option.attribute_id.to_string(),
        value: option.value,
        sort_order: option.sort_order,
        created_at: option.created_at.to_rfc3339(),
        updated_at: option.updated_at.to_rfc3339(),
    }
}

fn input_type_label(input_type: AttributeInputType) -> &'static str {
    match input_type {
        AttributeInputType::Text => "text",
        AttributeInputType::Number => "number",
        AttributeInputType::Select => "select",
    }
}
