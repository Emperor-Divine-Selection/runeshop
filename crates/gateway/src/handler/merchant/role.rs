use axum::{
    Extension,
    extract::{Path, State},
    http::{HeaderMap, header::USER_AGENT},
};
use serde::{Deserialize, Serialize};

use super::common::fetch_shop_id;
use crate::{
    grpc::{
        BusinessStatus, CreateMerchantRoleRequest, DeleteMerchantRoleRequest,
        ListMerchantRolesRequest, ListPermissionsRequest, MerchantRoleItem, PermissionScope,
        UpdateMerchantRoleRequest, attach_client_ip, attach_user_agent,
    },
    middleware::CurrentUser,
    state::GatewayState,
    transport::client_ip::ClientIp,
    transport::error::ApiError,
    transport::extract::ApiJson,
    transport::response::Envelope,
};

#[derive(Deserialize)]
pub struct CreateRoleBody {
    pub name: String,
    #[serde(default)]
    pub permissions: Vec<String>,
}

#[derive(Deserialize)]
pub struct UpdateRoleBody {
    #[serde(default)]
    pub name: Option<String>,
    /// 缺省 = 不改权限；`[]` = 清空权限
    #[serde(default)]
    pub permissions: Option<Vec<String>>,
}

#[derive(Serialize)]
pub struct PermissionReply {
    pub code: String,
    pub label: String,
    pub group_name: String,
    pub sort_order: i32,
    pub assignable: bool,
}

#[derive(Serialize)]
pub struct RoleReply {
    pub id: String,
    pub code: String,
    pub name: String,
    pub is_protected: bool,
    pub permissions: Vec<String>,
    pub created_at: String,
    pub updated_at: String,
}

pub async fn list_permissions(
    State(state): State<GatewayState>,
) -> Result<Envelope<Vec<PermissionReply>>, ApiError> {
    let reply = state
        .identity
        .clone()
        .list_permissions(tonic::Request::new(ListPermissionsRequest {
            scope: PermissionScope::Merchant as i32,
        }))
        .await?
        .into_inner();

    let Some(status) = reply.status else {
        return Err(ApiError::internal(
            "身份服务（identity）返回的数据缺少状态字段（status）",
        ));
    };
    if status.code != 0 {
        return Ok(Envelope::business(status));
    }

    Ok(Envelope::ok(
        reply
            .permissions
            .into_iter()
            .map(|permission| PermissionReply {
                code: permission.code,
                label: permission.label,
                group_name: permission.group_name,
                sort_order: permission.sort_order,
                assignable: permission.assignable,
            })
            .collect(),
    ))
}

pub async fn list_roles(
    State(state): State<GatewayState>,
    Extension(current): Extension<CurrentUser>,
) -> Result<Envelope<Vec<RoleReply>>, ApiError> {
    let shop_id = match fetch_shop_id(&state, &current).await? {
        Ok(shop_id) => shop_id,
        Err(status) => return Ok(Envelope::business(status)),
    };

    let reply = state
        .identity
        .clone()
        .list_merchant_roles(tonic::Request::new(ListMerchantRolesRequest { shop_id }))
        .await?
        .into_inner();

    let Some(status) = reply.status else {
        return Err(ApiError::internal(
            "身份服务（identity）返回的数据缺少状态字段（status）",
        ));
    };
    if status.code != 0 {
        return Ok(Envelope::business(status));
    }

    Ok(Envelope::ok(
        reply.roles.into_iter().map(to_role_reply).collect(),
    ))
}

pub async fn create_role(
    State(state): State<GatewayState>,
    Extension(current): Extension<CurrentUser>,
    ClientIp(ip): ClientIp,
    headers: HeaderMap,
    ApiJson(body): ApiJson<CreateRoleBody>,
) -> Result<Envelope<RoleReply>, ApiError> {
    let shop_id = match fetch_shop_id(&state, &current).await? {
        Ok(shop_id) => shop_id,
        Err(status) => return Ok(Envelope::business(status)),
    };
    let user_agent = headers
        .get(USER_AGENT)
        .and_then(|value| value.to_str().ok());

    let mut request = tonic::Request::new(CreateMerchantRoleRequest {
        shop_id,
        actor_id: current.id,
        name: body.name,
        permissions: body.permissions,
    });
    attach_client_ip(&mut request, ip);
    attach_user_agent(&mut request, user_agent);

    let reply = state
        .identity
        .clone()
        .create_merchant_role(request)
        .await?
        .into_inner();

    role_response(reply.status, reply.role)
}

pub async fn update_role(
    State(state): State<GatewayState>,
    Extension(current): Extension<CurrentUser>,
    ClientIp(ip): ClientIp,
    headers: HeaderMap,
    Path(role_id): Path<String>,
    ApiJson(body): ApiJson<UpdateRoleBody>,
) -> Result<Envelope<RoleReply>, ApiError> {
    let shop_id = match fetch_shop_id(&state, &current).await? {
        Ok(shop_id) => shop_id,
        Err(status) => return Ok(Envelope::business(status)),
    };
    let user_agent = headers
        .get(USER_AGENT)
        .and_then(|value| value.to_str().ok());

    let update_permissions = body.permissions.is_some();
    let permissions = body.permissions.unwrap_or_default();

    let mut request = tonic::Request::new(UpdateMerchantRoleRequest {
        role_id,
        shop_id,
        actor_id: current.id,
        name: body.name,
        update_permissions,
        permissions,
    });
    attach_client_ip(&mut request, ip);
    attach_user_agent(&mut request, user_agent);

    let reply = state
        .identity
        .clone()
        .update_merchant_role(request)
        .await?
        .into_inner();

    role_response(reply.status, reply.role)
}

pub async fn delete_role(
    State(state): State<GatewayState>,
    Extension(current): Extension<CurrentUser>,
    ClientIp(ip): ClientIp,
    headers: HeaderMap,
    Path(role_id): Path<String>,
) -> Result<Envelope<()>, ApiError> {
    let shop_id = match fetch_shop_id(&state, &current).await? {
        Ok(shop_id) => shop_id,
        Err(status) => return Ok(Envelope::business(status)),
    };
    let user_agent = headers
        .get(USER_AGENT)
        .and_then(|value| value.to_str().ok());

    let mut request = tonic::Request::new(DeleteMerchantRoleRequest {
        role_id,
        shop_id,
        actor_id: current.id,
    });
    attach_client_ip(&mut request, ip);
    attach_user_agent(&mut request, user_agent);

    let reply = state
        .identity
        .clone()
        .delete_merchant_role(request)
        .await?
        .into_inner();

    let Some(status) = reply.status else {
        return Err(ApiError::internal(
            "身份服务（identity）返回的数据缺少状态字段（status）",
        ));
    };
    if status.code != 0 {
        return Ok(Envelope::business(status));
    }

    Ok(Envelope::ok(()))
}

fn role_response(
    status: Option<BusinessStatus>,
    role: Option<MerchantRoleItem>,
) -> Result<Envelope<RoleReply>, ApiError> {
    let Some(status) = status else {
        return Err(ApiError::internal(
            "身份服务（identity）返回的数据缺少状态字段（status）",
        ));
    };
    if status.code != 0 {
        return Ok(Envelope::business(status));
    }

    let Some(role) = role else {
        return Err(ApiError::internal(
            "身份服务（identity）返回的数据缺少角色组（role）",
        ));
    };

    Ok(Envelope::ok(to_role_reply(role)))
}

fn to_role_reply(role: MerchantRoleItem) -> RoleReply {
    RoleReply {
        id: role.id,
        code: role.code,
        name: role.name,
        is_protected: role.is_protected,
        permissions: role.permissions,
        created_at: role.created_at,
        updated_at: role.updated_at,
    }
}
