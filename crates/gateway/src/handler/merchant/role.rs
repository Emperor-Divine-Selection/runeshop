use axum::extract::State;

use super::common::fetch_shop_id;
use crate::{
    grpc::{ListMerchantRolesRequest, ListPermissionsRequest, PermissionScope},
    handler::common::{PermissionReply, RoleReply, to_permission_reply},
    middleware::CurrentUser,
    state::GatewayState,
    transport::error::ApiError,
    transport::response::Envelope,
};
use axum::Extension;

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
            .map(to_permission_reply)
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
