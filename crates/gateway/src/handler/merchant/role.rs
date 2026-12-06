use axum::{Extension, extract::State};
use serde::Serialize;

use super::common::fetch_shop_id;
use crate::{
    grpc::{ListMerchantRolesRequest, ListPermissionsRequest, PermissionScope},
    middleware::CurrentUser,
    state::GatewayState,
    transport::error::ApiError,
    transport::response::Envelope,
};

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
        reply
            .roles
            .into_iter()
            .map(|role| RoleReply {
                id: role.id,
                code: role.code,
                name: role.name,
                is_protected: role.is_protected,
                permissions: role.permissions,
                created_at: role.created_at,
                updated_at: role.updated_at,
            })
            .collect(),
    ))
}
