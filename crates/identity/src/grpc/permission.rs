use tonic::{Request, Response, Status};

use crate::model::sea_orm_active_enums::PermissionScope as DomainPermissionScope;
use crate::service::permission;

use super::{
    IdentityState, ListPermissionsRequest, ListPermissionsResponse, PermissionItem,
    PermissionScope as ProtoPermissionScope, ok_status, to_business_status, to_transport_status,
};

pub async fn list_permissions(
    grpc: &IdentityState,
    request: Request<ListPermissionsRequest>,
) -> Result<Response<ListPermissionsResponse>, Status> {
    let input = request.into_inner();
    let scope = parse_scope(input.scope)?;

    match permission::list(&grpc.db, scope).await {
        Ok(rows) => Ok(Response::new(ListPermissionsResponse {
            status: Some(ok_status()),
            permissions: rows
                .into_iter()
                .map(|permission| PermissionItem {
                    code: permission.code,
                    label: permission.label,
                    group_name: permission.group_name,
                    sort_order: permission.sort_order,
                    assignable: permission.assignable,
                })
                .collect(),
        })),
        Err(err) => match to_business_status(&err) {
            Some(status) => Ok(Response::new(ListPermissionsResponse {
                status: Some(status),
                ..Default::default()
            })),
            None => Err(to_transport_status(err)),
        },
    }
}

fn parse_scope(value: i32) -> Result<DomainPermissionScope, Status> {
    match ProtoPermissionScope::try_from(value) {
        Ok(ProtoPermissionScope::Merchant) => Ok(DomainPermissionScope::Merchant),
        Ok(ProtoPermissionScope::Operator) => Ok(DomainPermissionScope::Operator),
        Ok(ProtoPermissionScope::Unspecified) | Err(_) => {
            Err(Status::invalid_argument("权限范围不正确"))
        }
    }
}
