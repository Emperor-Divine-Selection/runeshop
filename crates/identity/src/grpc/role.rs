use tonic::{Request, Response, Status};
use uuid::Uuid;

use crate::model::merchant_roles::Model as MerchantRoleModel;
use crate::model::operator_roles::Model as RoleModel;
use crate::service::merchant_role::{self, CreateMerchantRoleInput, UpdateMerchantRoleInput};
use crate::service::role::{self, AuditContext, CreateOperatorRoleInput, UpdateOperatorRoleInput};

use super::{
    CreateMerchantRoleRequest, CreateMerchantRoleResponse, CreateOperatorRoleRequest,
    CreateOperatorRoleResponse, DeleteMerchantRoleRequest, DeleteMerchantRoleResponse,
    DeleteOperatorRoleRequest, DeleteOperatorRoleResponse, IdentityState, ListMerchantRolesRequest,
    ListMerchantRolesResponse, ListOperatorRolesRequest, ListOperatorRolesResponse,
    MerchantRoleItem, OperatorRoleItem, UpdateMerchantRoleRequest, UpdateMerchantRoleResponse,
    UpdateOperatorRoleRequest, UpdateOperatorRoleResponse, ok_status, to_business_status,
    to_transport_status,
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
                .map(|detail| to_role_item(detail.role, detail.permissions))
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

pub async fn list_merchant_roles(
    grpc: &IdentityState,
    request: Request<ListMerchantRolesRequest>,
) -> Result<Response<ListMerchantRolesResponse>, Status> {
    let input = request.into_inner();
    let shop_id = parse_uuid(&input.shop_id, "店铺编号")?;

    match merchant_role::list_merchant_roles(&grpc.db, shop_id).await {
        Ok(rows) => Ok(Response::new(ListMerchantRolesResponse {
            status: Some(ok_status()),
            roles: rows
                .into_iter()
                .map(|detail| to_merchant_role_item(detail.role, detail.permissions))
                .collect(),
        })),
        Err(err) => match to_business_status(&err) {
            Some(status) => Ok(Response::new(ListMerchantRolesResponse {
                status: Some(status),
                ..Default::default()
            })),
            None => Err(to_transport_status(err)),
        },
    }
}

pub async fn create_merchant_role(
    grpc: &IdentityState,
    request: Request<CreateMerchantRoleRequest>,
) -> Result<Response<CreateMerchantRoleResponse>, Status> {
    let ip = super::client_ip(request.metadata());
    let user_agent = super::user_agent(request.metadata());
    let input = request.into_inner();
    let shop_id = parse_uuid(&input.shop_id, "店铺编号")?;
    let audit_ctx = AuditContext {
        actor_id: parse_uuid(&input.actor_id, "操作者编号")?,
        ip,
        user_agent,
    };

    let result = merchant_role::create_merchant_role(
        &grpc.db,
        shop_id,
        CreateMerchantRoleInput {
            name: input.name,
            permissions: input.permissions,
        },
        &audit_ctx,
    )
    .await;

    match result {
        Ok(detail) => Ok(Response::new(CreateMerchantRoleResponse {
            status: Some(ok_status()),
            role: Some(to_merchant_role_item(detail.role, detail.permissions)),
        })),
        Err(err) => match to_business_status(&err) {
            Some(status) => Ok(Response::new(CreateMerchantRoleResponse {
                status: Some(status),
                ..Default::default()
            })),
            None => Err(to_transport_status(err)),
        },
    }
}

pub async fn update_merchant_role(
    grpc: &IdentityState,
    request: Request<UpdateMerchantRoleRequest>,
) -> Result<Response<UpdateMerchantRoleResponse>, Status> {
    let ip = super::client_ip(request.metadata());
    let user_agent = super::user_agent(request.metadata());
    let input = request.into_inner();
    let shop_id = parse_uuid(&input.shop_id, "店铺编号")?;
    let audit_ctx = AuditContext {
        actor_id: parse_uuid(&input.actor_id, "操作者编号")?,
        ip,
        user_agent,
    };

    let permissions = if input.update_permissions {
        Some(input.permissions)
    } else {
        None
    };

    let result = merchant_role::update_merchant_role(
        &grpc.db,
        shop_id,
        &input.role_id,
        UpdateMerchantRoleInput {
            name: input.name,
            permissions,
        },
        &audit_ctx,
    )
    .await;

    match result {
        Ok(detail) => Ok(Response::new(UpdateMerchantRoleResponse {
            status: Some(ok_status()),
            role: Some(to_merchant_role_item(detail.role, detail.permissions)),
        })),
        Err(err) => match to_business_status(&err) {
            Some(status) => Ok(Response::new(UpdateMerchantRoleResponse {
                status: Some(status),
                ..Default::default()
            })),
            None => Err(to_transport_status(err)),
        },
    }
}

pub async fn delete_merchant_role(
    grpc: &IdentityState,
    request: Request<DeleteMerchantRoleRequest>,
) -> Result<Response<DeleteMerchantRoleResponse>, Status> {
    let ip = super::client_ip(request.metadata());
    let user_agent = super::user_agent(request.metadata());
    let input = request.into_inner();
    let shop_id = parse_uuid(&input.shop_id, "店铺编号")?;
    let audit_ctx = AuditContext {
        actor_id: parse_uuid(&input.actor_id, "操作者编号")?,
        ip,
        user_agent,
    };

    let result =
        merchant_role::delete_merchant_role(&grpc.db, shop_id, &input.role_id, &audit_ctx).await;

    match result {
        Ok(()) => Ok(Response::new(DeleteMerchantRoleResponse {
            status: Some(ok_status()),
        })),
        Err(err) => match to_business_status(&err) {
            Some(status) => Ok(Response::new(DeleteMerchantRoleResponse {
                status: Some(status),
            })),
            None => Err(to_transport_status(err)),
        },
    }
}

pub async fn create_operator_role(
    grpc: &IdentityState,
    request: Request<CreateOperatorRoleRequest>,
) -> Result<Response<CreateOperatorRoleResponse>, Status> {
    let ip = super::client_ip(request.metadata());
    let user_agent = super::user_agent(request.metadata());
    let input = request.into_inner();
    let audit_ctx = AuditContext {
        actor_id: parse_uuid(&input.actor_id, "操作者编号")?,
        ip,
        user_agent,
    };

    let result = role::create_operator_role(
        &grpc.db,
        CreateOperatorRoleInput {
            name: input.name,
            permissions: input.permissions,
        },
        &audit_ctx,
    )
    .await;

    match result {
        Ok(detail) => Ok(Response::new(CreateOperatorRoleResponse {
            status: Some(ok_status()),
            role: Some(to_role_item(detail.role, detail.permissions)),
        })),
        Err(err) => match to_business_status(&err) {
            Some(status) => Ok(Response::new(CreateOperatorRoleResponse {
                status: Some(status),
                ..Default::default()
            })),
            None => Err(to_transport_status(err)),
        },
    }
}

pub async fn update_operator_role(
    grpc: &IdentityState,
    request: Request<UpdateOperatorRoleRequest>,
) -> Result<Response<UpdateOperatorRoleResponse>, Status> {
    let ip = super::client_ip(request.metadata());
    let user_agent = super::user_agent(request.metadata());
    let input = request.into_inner();
    let audit_ctx = AuditContext {
        actor_id: parse_uuid(&input.actor_id, "操作者编号")?,
        ip,
        user_agent,
    };

    let permissions = if input.update_permissions {
        Some(input.permissions)
    } else {
        None
    };

    let result = role::update_operator_role(
        &grpc.db,
        &input.role_id,
        UpdateOperatorRoleInput {
            name: input.name,
            permissions,
        },
        &audit_ctx,
    )
    .await;

    match result {
        Ok(detail) => Ok(Response::new(UpdateOperatorRoleResponse {
            status: Some(ok_status()),
            role: Some(to_role_item(detail.role, detail.permissions)),
        })),
        Err(err) => match to_business_status(&err) {
            Some(status) => Ok(Response::new(UpdateOperatorRoleResponse {
                status: Some(status),
                ..Default::default()
            })),
            None => Err(to_transport_status(err)),
        },
    }
}

pub async fn delete_operator_role(
    grpc: &IdentityState,
    request: Request<DeleteOperatorRoleRequest>,
) -> Result<Response<DeleteOperatorRoleResponse>, Status> {
    let ip = super::client_ip(request.metadata());
    let user_agent = super::user_agent(request.metadata());
    let input = request.into_inner();
    let audit_ctx = AuditContext {
        actor_id: parse_uuid(&input.actor_id, "操作者编号")?,
        ip,
        user_agent,
    };

    let result = role::delete_operator_role(&grpc.db, &input.role_id, &audit_ctx).await;

    match result {
        Ok(()) => Ok(Response::new(DeleteOperatorRoleResponse {
            status: Some(ok_status()),
        })),
        Err(err) => match to_business_status(&err) {
            Some(status) => Ok(Response::new(DeleteOperatorRoleResponse {
                status: Some(status),
            })),
            None => Err(to_transport_status(err)),
        },
    }
}

fn parse_uuid(raw: &str, label: &str) -> Result<Uuid, Status> {
    Uuid::parse_str(raw).map_err(|_| Status::invalid_argument(format!("{label}格式不正确")))
}

fn to_role_item(role: RoleModel, permissions: Vec<String>) -> OperatorRoleItem {
    OperatorRoleItem {
        id: role.id.to_string(),
        code: role.code,
        name: role.name,
        is_protected: role.is_protected,
        permissions,
        created_at: role.created_at.to_rfc3339(),
        updated_at: role.updated_at.to_rfc3339(),
    }
}

fn to_merchant_role_item(role: MerchantRoleModel, permissions: Vec<String>) -> MerchantRoleItem {
    MerchantRoleItem {
        id: role.id.to_string(),
        code: role.code,
        name: role.name,
        is_protected: role.is_protected,
        permissions,
        created_at: role.created_at.to_rfc3339(),
        updated_at: role.updated_at.to_rfc3339(),
    }
}
