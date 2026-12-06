use tonic::{Request, Response, Status};

use crate::service::role;

use super::{
    IdentityState, ListOperatorRolesRequest, ListOperatorRolesResponse, OperatorRoleItem,
    ok_status, to_business_status, to_transport_status,
};

pub async fn list_operator_roles(
    grpc: &IdentityState,
    _request: Request<ListOperatorRolesRequest>,
) -> Result<Response<ListOperatorRolesResponse>, Status> {
    match role::list_operator_roles(&grpc.db).await {
        Ok(rows) => Ok(Response::new(ListOperatorRolesResponse {
            status: Some(ok_status()),
            roles: rows
                .into_iter()
                .map(|detail| OperatorRoleItem {
                    id: detail.role.id.to_string(),
                    code: detail.role.code,
                    name: detail.role.name,
                    is_protected: detail.role.is_protected,
                    permissions: detail.permissions,
                    created_at: detail.role.created_at.to_rfc3339(),
                    updated_at: detail.role.updated_at.to_rfc3339(),
                })
                .collect(),
        })),
        Err(err) => match to_business_status(&err) {
            Some(status) => Ok(Response::new(ListOperatorRolesResponse {
                status: Some(status),
                ..Default::default()
            })),
            None => Err(to_transport_status(err)),
        },
    }
}
