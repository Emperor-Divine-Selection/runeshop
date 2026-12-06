use tonic::{Request, Response, Status};

use super::common::{audit_context, ok_status, to_business_status, to_transport_status};
use super::{
    CreateSpecGroupRequest, CreateSpecGroupResponse, CreateSpecValueRequest,
    CreateSpecValueResponse, DeleteSpecGroupRequest, DeleteSpecGroupResponse,
    DeleteSpecValueRequest, DeleteSpecValueResponse, ListSpecGroupsRequest, ListSpecGroupsResponse,
    SpecGroupItem, SpecValueItem, UpdateSpecGroupRequest, UpdateSpecGroupResponse,
    UpdateSpecValueRequest, UpdateSpecValueResponse,
};
use crate::model::spec_values::Model as SpecValueModel;
use crate::service::spec::{
    self as spec_service, CreateSpecGroupInput, CreateSpecValueInput,
    SpecGroupItem as SpecGroupItemData, UpdateSpecGroupInput, UpdateSpecValueInput,
};
use crate::state::CatalogState;

pub async fn list_spec_groups(
    state: &CatalogState,
    _request: Request<ListSpecGroupsRequest>,
) -> Result<Response<ListSpecGroupsResponse>, Status> {
    let result = spec_service::list(&state.db).await;

    match result {
        Ok(items) => Ok(Response::new(ListSpecGroupsResponse {
            status: Some(ok_status()),
            groups: items.into_iter().map(to_spec_group_item).collect(),
        })),
        Err(err) => match to_business_status(&err) {
            Some(status) => Ok(Response::new(ListSpecGroupsResponse {
                status: Some(status),
                ..Default::default()
            })),
            None => Err(to_transport_status(err)),
        },
    }
}

pub async fn create_spec_group(
    state: &CatalogState,
    request: Request<CreateSpecGroupRequest>,
) -> Result<Response<CreateSpecGroupResponse>, Status> {
    let audit_ctx = audit_context(request.metadata())?;
    let input = request.into_inner();
    let result = spec_service::create_group(
        &state.db,
        CreateSpecGroupInput {
            name: input.name,
            sort_order: input.sort_order,
        },
        &audit_ctx,
    )
    .await;

    match result {
        Ok(item) => Ok(Response::new(CreateSpecGroupResponse {
            status: Some(ok_status()),
            group: Some(to_spec_group_item(item)),
        })),
        Err(err) => match to_business_status(&err) {
            Some(status) => Ok(Response::new(CreateSpecGroupResponse {
                status: Some(status),
                ..Default::default()
            })),
            None => Err(to_transport_status(err)),
        },
    }
}

pub async fn update_spec_group(
    state: &CatalogState,
    request: Request<UpdateSpecGroupRequest>,
) -> Result<Response<UpdateSpecGroupResponse>, Status> {
    let audit_ctx = audit_context(request.metadata())?;
    let input = request.into_inner();
    let result = spec_service::update_group(
        &state.db,
        &input.group_id,
        UpdateSpecGroupInput {
            name: input.name,
            sort_order: input.sort_order,
        },
        &audit_ctx,
    )
    .await;

    match result {
        Ok(item) => Ok(Response::new(UpdateSpecGroupResponse {
            status: Some(ok_status()),
            group: Some(to_spec_group_item(item)),
        })),
        Err(err) => match to_business_status(&err) {
            Some(status) => Ok(Response::new(UpdateSpecGroupResponse {
                status: Some(status),
                ..Default::default()
            })),
            None => Err(to_transport_status(err)),
        },
    }
}

pub async fn delete_spec_group(
    state: &CatalogState,
    request: Request<DeleteSpecGroupRequest>,
) -> Result<Response<DeleteSpecGroupResponse>, Status> {
    let audit_ctx = audit_context(request.metadata())?;
    let input = request.into_inner();
    let result = spec_service::delete_group(&state.db, &input.group_id, &audit_ctx).await;

    match result {
        Ok(()) => Ok(Response::new(DeleteSpecGroupResponse {
            status: Some(ok_status()),
        })),
        Err(err) => match to_business_status(&err) {
            Some(status) => Ok(Response::new(DeleteSpecGroupResponse {
                status: Some(status),
            })),
            None => Err(to_transport_status(err)),
        },
    }
}

pub async fn create_spec_value(
    state: &CatalogState,
    request: Request<CreateSpecValueRequest>,
) -> Result<Response<CreateSpecValueResponse>, Status> {
    let audit_ctx = audit_context(request.metadata())?;
    let input = request.into_inner();
    let result = spec_service::create_value(
        &state.db,
        CreateSpecValueInput {
            group_id: input.group_id,
            value: input.value,
            sort_order: input.sort_order,
        },
        &audit_ctx,
    )
    .await;

    match result {
        Ok(value) => Ok(Response::new(CreateSpecValueResponse {
            status: Some(ok_status()),
            value: Some(to_spec_value_item(value)),
        })),
        Err(err) => match to_business_status(&err) {
            Some(status) => Ok(Response::new(CreateSpecValueResponse {
                status: Some(status),
                ..Default::default()
            })),
            None => Err(to_transport_status(err)),
        },
    }
}

pub async fn update_spec_value(
    state: &CatalogState,
    request: Request<UpdateSpecValueRequest>,
) -> Result<Response<UpdateSpecValueResponse>, Status> {
    let audit_ctx = audit_context(request.metadata())?;
    let input = request.into_inner();
    let result = spec_service::update_value(
        &state.db,
        &input.value_id,
        UpdateSpecValueInput {
            value: input.value,
            sort_order: input.sort_order,
        },
        &audit_ctx,
    )
    .await;

    match result {
        Ok(value) => Ok(Response::new(UpdateSpecValueResponse {
            status: Some(ok_status()),
            value: Some(to_spec_value_item(value)),
        })),
        Err(err) => match to_business_status(&err) {
            Some(status) => Ok(Response::new(UpdateSpecValueResponse {
                status: Some(status),
                ..Default::default()
            })),
            None => Err(to_transport_status(err)),
        },
    }
}

pub async fn delete_spec_value(
    state: &CatalogState,
    request: Request<DeleteSpecValueRequest>,
) -> Result<Response<DeleteSpecValueResponse>, Status> {
    let audit_ctx = audit_context(request.metadata())?;
    let input = request.into_inner();
    let result = spec_service::delete_value(&state.db, &input.value_id, &audit_ctx).await;

    match result {
        Ok(()) => Ok(Response::new(DeleteSpecValueResponse {
            status: Some(ok_status()),
        })),
        Err(err) => match to_business_status(&err) {
            Some(status) => Ok(Response::new(DeleteSpecValueResponse {
                status: Some(status),
            })),
            None => Err(to_transport_status(err)),
        },
    }
}

fn to_spec_group_item(item: SpecGroupItemData) -> SpecGroupItem {
    SpecGroupItem {
        id: item.group.id.to_string(),
        name: item.group.name,
        sort_order: item.group.sort_order,
        values: item.values.into_iter().map(to_spec_value_item).collect(),
        created_at: item.group.created_at.to_rfc3339(),
        updated_at: item.group.updated_at.to_rfc3339(),
    }
}

fn to_spec_value_item(value: SpecValueModel) -> SpecValueItem {
    SpecValueItem {
        id: value.id.to_string(),
        group_id: value.spec_group_id.to_string(),
        value: value.value,
        sort_order: value.sort_order,
        created_at: value.created_at.to_rfc3339(),
        updated_at: value.updated_at.to_rfc3339(),
    }
}
