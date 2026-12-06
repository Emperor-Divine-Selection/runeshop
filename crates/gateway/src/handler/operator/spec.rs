use axum::{
    Extension,
    extract::{Path, State},
    http::HeaderMap,
};
use serde::{Deserialize, Serialize};

use crate::{
    grpc::BusinessStatus,
    grpc::catalog::{
        CreateSpecGroupRequest, CreateSpecValueRequest, DeleteSpecGroupRequest,
        DeleteSpecValueRequest, ListSpecGroupsRequest, SpecGroupItem, SpecValueItem,
        UpdateSpecGroupRequest, UpdateSpecValueRequest,
    },
    middleware::CurrentUser,
    state::GatewayState,
    transport::client_ip::ClientIp,
    transport::error::ApiError,
    transport::extract::ApiJson,
    transport::response::Envelope,
};

use super::attach_audit_metadata;

#[derive(Serialize)]
pub struct SpecValueReply {
    pub id: String,
    pub group_id: String,
    pub value: String,
    pub sort_order: i32,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Serialize)]
pub struct SpecGroupReply {
    pub id: String,
    pub name: String,
    pub sort_order: i32,
    pub values: Vec<SpecValueReply>,
    pub created_at: String,
    pub updated_at: String,
}

pub async fn list_spec_groups(
    State(state): State<GatewayState>,
) -> Result<Envelope<Vec<SpecGroupReply>>, ApiError> {
    let request = tonic::Request::new(ListSpecGroupsRequest {});

    let reply = state
        .catalog
        .clone()
        .list_spec_groups(request)
        .await?
        .into_inner();

    let Some(status) = reply.status else {
        return Err(ApiError::internal(
            "商品服务（catalog）返回的数据缺少状态字段（status）",
        ));
    };
    if status.code != 0 {
        return Ok(Envelope::business(BusinessStatus {
            code: status.code,
            message: status.message,
        }));
    }

    Ok(Envelope::ok(
        reply.groups.into_iter().map(to_group_reply).collect(),
    ))
}

#[derive(Deserialize)]
pub struct CreateSpecGroupBody {
    pub name: String,
    #[serde(default)]
    pub sort_order: i32,
}

pub async fn create_spec_group(
    State(state): State<GatewayState>,
    Extension(current): Extension<CurrentUser>,
    ClientIp(ip): ClientIp,
    headers: HeaderMap,
    ApiJson(body): ApiJson<CreateSpecGroupBody>,
) -> Result<Envelope<SpecGroupReply>, ApiError> {
    let mut request = tonic::Request::new(CreateSpecGroupRequest {
        name: body.name,
        sort_order: body.sort_order,
    });
    attach_audit_metadata(&mut request, &current, ip, &headers);

    let reply = state
        .catalog
        .clone()
        .create_spec_group(request)
        .await?
        .into_inner();

    group_reply(reply.status, reply.group)
}

#[derive(Deserialize)]
pub struct UpdateSpecGroupBody {
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub sort_order: Option<i32>,
}

pub async fn update_spec_group(
    State(state): State<GatewayState>,
    Extension(current): Extension<CurrentUser>,
    ClientIp(ip): ClientIp,
    headers: HeaderMap,
    Path(group_id): Path<String>,
    ApiJson(body): ApiJson<UpdateSpecGroupBody>,
) -> Result<Envelope<SpecGroupReply>, ApiError> {
    let mut request = tonic::Request::new(UpdateSpecGroupRequest {
        group_id,
        name: body.name,
        sort_order: body.sort_order,
    });
    attach_audit_metadata(&mut request, &current, ip, &headers);

    let reply = state
        .catalog
        .clone()
        .update_spec_group(request)
        .await?
        .into_inner();

    group_reply(reply.status, reply.group)
}

pub async fn delete_spec_group(
    State(state): State<GatewayState>,
    Extension(current): Extension<CurrentUser>,
    ClientIp(ip): ClientIp,
    headers: HeaderMap,
    Path(group_id): Path<String>,
) -> Result<Envelope<()>, ApiError> {
    let mut request = tonic::Request::new(DeleteSpecGroupRequest { group_id });
    attach_audit_metadata(&mut request, &current, ip, &headers);

    let reply = state
        .catalog
        .clone()
        .delete_spec_group(request)
        .await?
        .into_inner();

    let Some(status) = reply.status else {
        return Err(ApiError::internal(
            "商品服务（catalog）返回的数据缺少状态字段（status）",
        ));
    };
    if status.code != 0 {
        return Ok(Envelope::business(BusinessStatus {
            code: status.code,
            message: status.message,
        }));
    }

    Ok(Envelope::ok(()))
}

#[derive(Deserialize)]
pub struct CreateSpecValueBody {
    pub value: String,
    #[serde(default)]
    pub sort_order: i32,
}

pub async fn create_spec_value(
    State(state): State<GatewayState>,
    Extension(current): Extension<CurrentUser>,
    ClientIp(ip): ClientIp,
    headers: HeaderMap,
    Path(group_id): Path<String>,
    ApiJson(body): ApiJson<CreateSpecValueBody>,
) -> Result<Envelope<SpecValueReply>, ApiError> {
    let mut request = tonic::Request::new(CreateSpecValueRequest {
        group_id,
        value: body.value,
        sort_order: body.sort_order,
    });
    attach_audit_metadata(&mut request, &current, ip, &headers);

    let reply = state
        .catalog
        .clone()
        .create_spec_value(request)
        .await?
        .into_inner();

    value_reply(reply.status, reply.value)
}

#[derive(Deserialize)]
pub struct UpdateSpecValueBody {
    #[serde(default)]
    pub value: Option<String>,
    #[serde(default)]
    pub sort_order: Option<i32>,
}

pub async fn update_spec_value(
    State(state): State<GatewayState>,
    Extension(current): Extension<CurrentUser>,
    ClientIp(ip): ClientIp,
    headers: HeaderMap,
    Path(value_id): Path<String>,
    ApiJson(body): ApiJson<UpdateSpecValueBody>,
) -> Result<Envelope<SpecValueReply>, ApiError> {
    let mut request = tonic::Request::new(UpdateSpecValueRequest {
        value_id,
        value: body.value,
        sort_order: body.sort_order,
    });
    attach_audit_metadata(&mut request, &current, ip, &headers);

    let reply = state
        .catalog
        .clone()
        .update_spec_value(request)
        .await?
        .into_inner();

    value_reply(reply.status, reply.value)
}

pub async fn delete_spec_value(
    State(state): State<GatewayState>,
    Extension(current): Extension<CurrentUser>,
    ClientIp(ip): ClientIp,
    headers: HeaderMap,
    Path(value_id): Path<String>,
) -> Result<Envelope<()>, ApiError> {
    let mut request = tonic::Request::new(DeleteSpecValueRequest { value_id });
    attach_audit_metadata(&mut request, &current, ip, &headers);

    let reply = state
        .catalog
        .clone()
        .delete_spec_value(request)
        .await?
        .into_inner();

    let Some(status) = reply.status else {
        return Err(ApiError::internal(
            "商品服务（catalog）返回的数据缺少状态字段（status）",
        ));
    };
    if status.code != 0 {
        return Ok(Envelope::business(BusinessStatus {
            code: status.code,
            message: status.message,
        }));
    }

    Ok(Envelope::ok(()))
}

fn group_reply(
    status: Option<crate::grpc::catalog::BusinessStatus>,
    group: Option<SpecGroupItem>,
) -> Result<Envelope<SpecGroupReply>, ApiError> {
    let Some(status) = status else {
        return Err(ApiError::internal(
            "商品服务（catalog）返回的数据缺少状态字段（status）",
        ));
    };
    if status.code != 0 {
        return Ok(Envelope::business(BusinessStatus {
            code: status.code,
            message: status.message,
        }));
    }

    let Some(group) = group else {
        return Err(ApiError::internal(
            "商品服务（catalog）返回的数据缺少规格组（group）",
        ));
    };

    Ok(Envelope::ok(to_group_reply(group)))
}

fn value_reply(
    status: Option<crate::grpc::catalog::BusinessStatus>,
    value: Option<SpecValueItem>,
) -> Result<Envelope<SpecValueReply>, ApiError> {
    let Some(status) = status else {
        return Err(ApiError::internal(
            "商品服务（catalog）返回的数据缺少状态字段（status）",
        ));
    };
    if status.code != 0 {
        return Ok(Envelope::business(BusinessStatus {
            code: status.code,
            message: status.message,
        }));
    }

    let Some(value) = value else {
        return Err(ApiError::internal(
            "商品服务（catalog）返回的数据缺少规格值（value）",
        ));
    };

    Ok(Envelope::ok(to_value_reply(value)))
}

fn to_group_reply(item: SpecGroupItem) -> SpecGroupReply {
    SpecGroupReply {
        id: item.id,
        name: item.name,
        sort_order: item.sort_order,
        values: item.values.into_iter().map(to_value_reply).collect(),
        created_at: item.created_at,
        updated_at: item.updated_at,
    }
}

fn to_value_reply(item: SpecValueItem) -> SpecValueReply {
    SpecValueReply {
        id: item.id,
        group_id: item.group_id,
        value: item.value,
        sort_order: item.sort_order,
        created_at: item.created_at,
        updated_at: item.updated_at,
    }
}
