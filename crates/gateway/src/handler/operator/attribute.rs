use axum::{
    Extension,
    extract::{Path, State},
    http::HeaderMap,
};
use serde::{Deserialize, Serialize};

use crate::{
    grpc::BusinessStatus,
    grpc::catalog::{
        AttributeItem, AttributeOptionItem, CreateAttributeOptionRequest, CreateAttributeRequest,
        DeleteAttributeOptionRequest, DeleteAttributeRequest, ListAttributesRequest,
        UpdateAttributeOptionRequest, UpdateAttributeRequest,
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
pub struct AttributeOptionReply {
    pub id: String,
    pub attribute_id: String,
    pub value: String,
    pub sort_order: i32,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Serialize)]
pub struct AttributeReply {
    pub id: String,
    pub category_id: String,
    pub name: String,
    pub input_type: String,
    pub is_required: bool,
    pub sort_order: i32,
    pub options: Vec<AttributeOptionReply>,
    pub created_at: String,
    pub updated_at: String,
}

pub async fn list_attributes(
    State(state): State<GatewayState>,
    Path(category_id): Path<String>,
) -> Result<Envelope<Vec<AttributeReply>>, ApiError> {
    let request = tonic::Request::new(ListAttributesRequest { category_id });

    let reply = state
        .catalog
        .clone()
        .list_attributes(request)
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
        reply
            .attributes
            .into_iter()
            .map(to_attribute_reply)
            .collect(),
    ))
}

#[derive(Deserialize)]
pub struct CreateAttributeBody {
    pub name: String,
    pub input_type: String,
    #[serde(default)]
    pub is_required: bool,
    #[serde(default)]
    pub sort_order: i32,
}

pub async fn create_attribute(
    State(state): State<GatewayState>,
    Extension(current): Extension<CurrentUser>,
    ClientIp(ip): ClientIp,
    headers: HeaderMap,
    Path(category_id): Path<String>,
    ApiJson(body): ApiJson<CreateAttributeBody>,
) -> Result<Envelope<AttributeReply>, ApiError> {
    let mut request = tonic::Request::new(CreateAttributeRequest {
        category_id,
        name: body.name,
        input_type: body.input_type,
        is_required: body.is_required,
        sort_order: body.sort_order,
    });
    attach_audit_metadata(&mut request, &current, ip, &headers);

    let reply = state
        .catalog
        .clone()
        .create_attribute(request)
        .await?
        .into_inner();

    attribute_reply(reply.status, reply.attribute)
}

#[derive(Deserialize)]
pub struct UpdateAttributeBody {
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub input_type: Option<String>,
    #[serde(default)]
    pub is_required: Option<bool>,
    #[serde(default)]
    pub sort_order: Option<i32>,
}

pub async fn update_attribute(
    State(state): State<GatewayState>,
    Extension(current): Extension<CurrentUser>,
    ClientIp(ip): ClientIp,
    headers: HeaderMap,
    Path(attribute_id): Path<String>,
    ApiJson(body): ApiJson<UpdateAttributeBody>,
) -> Result<Envelope<AttributeReply>, ApiError> {
    let mut request = tonic::Request::new(UpdateAttributeRequest {
        attribute_id,
        name: body.name,
        input_type: body.input_type,
        is_required: body.is_required,
        sort_order: body.sort_order,
    });
    attach_audit_metadata(&mut request, &current, ip, &headers);

    let reply = state
        .catalog
        .clone()
        .update_attribute(request)
        .await?
        .into_inner();

    attribute_reply(reply.status, reply.attribute)
}

pub async fn delete_attribute(
    State(state): State<GatewayState>,
    Extension(current): Extension<CurrentUser>,
    ClientIp(ip): ClientIp,
    headers: HeaderMap,
    Path(attribute_id): Path<String>,
) -> Result<Envelope<()>, ApiError> {
    let mut request = tonic::Request::new(DeleteAttributeRequest { attribute_id });
    attach_audit_metadata(&mut request, &current, ip, &headers);

    let reply = state
        .catalog
        .clone()
        .delete_attribute(request)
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
pub struct CreateAttributeOptionBody {
    pub value: String,
    #[serde(default)]
    pub sort_order: i32,
}

pub async fn create_attribute_option(
    State(state): State<GatewayState>,
    Extension(current): Extension<CurrentUser>,
    ClientIp(ip): ClientIp,
    headers: HeaderMap,
    Path(attribute_id): Path<String>,
    ApiJson(body): ApiJson<CreateAttributeOptionBody>,
) -> Result<Envelope<AttributeOptionReply>, ApiError> {
    let mut request = tonic::Request::new(CreateAttributeOptionRequest {
        attribute_id,
        value: body.value,
        sort_order: body.sort_order,
    });
    attach_audit_metadata(&mut request, &current, ip, &headers);

    let reply = state
        .catalog
        .clone()
        .create_attribute_option(request)
        .await?
        .into_inner();

    option_reply(reply.status, reply.option)
}

#[derive(Deserialize)]
pub struct UpdateAttributeOptionBody {
    #[serde(default)]
    pub value: Option<String>,
    #[serde(default)]
    pub sort_order: Option<i32>,
}

pub async fn update_attribute_option(
    State(state): State<GatewayState>,
    Extension(current): Extension<CurrentUser>,
    ClientIp(ip): ClientIp,
    headers: HeaderMap,
    Path(option_id): Path<String>,
    ApiJson(body): ApiJson<UpdateAttributeOptionBody>,
) -> Result<Envelope<AttributeOptionReply>, ApiError> {
    let mut request = tonic::Request::new(UpdateAttributeOptionRequest {
        option_id,
        value: body.value,
        sort_order: body.sort_order,
    });
    attach_audit_metadata(&mut request, &current, ip, &headers);

    let reply = state
        .catalog
        .clone()
        .update_attribute_option(request)
        .await?
        .into_inner();

    option_reply(reply.status, reply.option)
}

pub async fn delete_attribute_option(
    State(state): State<GatewayState>,
    Extension(current): Extension<CurrentUser>,
    ClientIp(ip): ClientIp,
    headers: HeaderMap,
    Path(option_id): Path<String>,
) -> Result<Envelope<()>, ApiError> {
    let mut request = tonic::Request::new(DeleteAttributeOptionRequest { option_id });
    attach_audit_metadata(&mut request, &current, ip, &headers);

    let reply = state
        .catalog
        .clone()
        .delete_attribute_option(request)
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

fn attribute_reply(
    status: Option<crate::grpc::catalog::BusinessStatus>,
    attribute: Option<AttributeItem>,
) -> Result<Envelope<AttributeReply>, ApiError> {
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

    let Some(attribute) = attribute else {
        return Err(ApiError::internal(
            "商品服务（catalog）返回的数据缺少参数（attribute）",
        ));
    };

    Ok(Envelope::ok(to_attribute_reply(attribute)))
}

fn option_reply(
    status: Option<crate::grpc::catalog::BusinessStatus>,
    option: Option<AttributeOptionItem>,
) -> Result<Envelope<AttributeOptionReply>, ApiError> {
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

    let Some(option) = option else {
        return Err(ApiError::internal(
            "商品服务（catalog）返回的数据缺少选项（option）",
        ));
    };

    Ok(Envelope::ok(to_option_reply(option)))
}

fn to_attribute_reply(item: AttributeItem) -> AttributeReply {
    AttributeReply {
        id: item.id,
        category_id: item.category_id,
        name: item.name,
        input_type: item.input_type,
        is_required: item.is_required,
        sort_order: item.sort_order,
        options: item.options.into_iter().map(to_option_reply).collect(),
        created_at: item.created_at,
        updated_at: item.updated_at,
    }
}

fn to_option_reply(item: AttributeOptionItem) -> AttributeOptionReply {
    AttributeOptionReply {
        id: item.id,
        attribute_id: item.attribute_id,
        value: item.value,
        sort_order: item.sort_order,
        created_at: item.created_at,
        updated_at: item.updated_at,
    }
}
