use tonic::{Request, Response, Status};
use uuid::Uuid;

use crate::service::avatar;
use crate::service::role::AuditContext;
use crate::service::staff::{self, CreateStaffInput, StaffListItem};

use super::{
    CreateMerchantStaffRequest, CreateMerchantStaffResponse, IdentityState,
    ListMerchantStaffRequest, ListMerchantStaffResponse, MerchantStaffItem,
    ResetMerchantStaffPasswordRequest, ResetMerchantStaffPasswordResponse,
    SetMerchantStaffStatusRequest, SetMerchantStaffStatusResponse, UpdateMerchantStaffRequest,
    UpdateMerchantStaffResponse, ok_status, to_business_status, to_transport_status,
};

pub async fn list_merchant_staff(
    grpc: &IdentityState,
    request: Request<ListMerchantStaffRequest>,
) -> Result<Response<ListMerchantStaffResponse>, Status> {
    let input = request.into_inner();
    let shop_id = parse_uuid(&input.shop_id, "店铺编号")?;

    match staff::list(
        &grpc.db,
        shop_id,
        Some(input.status),
        Some(input.keyword),
        input.page,
        input.page_size,
    )
    .await
    {
        Ok(page) => Ok(Response::new(ListMerchantStaffResponse {
            status: Some(ok_status()),
            staff: page
                .items
                .into_iter()
                .map(|item| to_staff_item(grpc, item))
                .collect(),
            total: page.total,
            page: page.page,
            page_size: page.page_size,
        })),
        Err(err) => match to_business_status(&err) {
            Some(status) => Ok(Response::new(ListMerchantStaffResponse {
                status: Some(status),
                ..Default::default()
            })),
            None => Err(to_transport_status(err)),
        },
    }
}

pub async fn create_merchant_staff(
    grpc: &IdentityState,
    request: Request<CreateMerchantStaffRequest>,
) -> Result<Response<CreateMerchantStaffResponse>, Status> {
    let ip = super::client_ip(request.metadata());
    let user_agent = super::user_agent(request.metadata());
    let input = request.into_inner();

    let shop_id = parse_uuid(&input.shop_id, "店铺编号")?;
    let audit_ctx = AuditContext {
        actor_id: parse_uuid(&input.actor_id, "操作者编号")?,
        ip,
        user_agent,
    };

    let result = staff::create(
        &grpc.db,
        shop_id,
        CreateStaffInput {
            username: input.username,
            email: input.email,
            password: input.password,
            role_id: input.role_id,
        },
        &audit_ctx,
    )
    .await;

    match result {
        Ok(item) => Ok(Response::new(CreateMerchantStaffResponse {
            status: Some(ok_status()),
            staff: Some(to_staff_item(grpc, item)),
        })),
        Err(err) => match to_business_status(&err) {
            Some(status) => Ok(Response::new(CreateMerchantStaffResponse {
                status: Some(status),
                ..Default::default()
            })),
            None => Err(to_transport_status(err)),
        },
    }
}

pub async fn update_merchant_staff(
    grpc: &IdentityState,
    request: Request<UpdateMerchantStaffRequest>,
) -> Result<Response<UpdateMerchantStaffResponse>, Status> {
    let ip = super::client_ip(request.metadata());
    let user_agent = super::user_agent(request.metadata());
    let input = request.into_inner();
    let shop_id = parse_uuid(&input.shop_id, "店铺编号")?;
    let audit_ctx = AuditContext {
        actor_id: parse_uuid(&input.actor_id, "操作者编号")?,
        ip,
        user_agent,
    };

    let result = staff::update_role(
        &grpc.db,
        shop_id,
        &input.staff_id,
        &input.role_id,
        &audit_ctx,
    )
    .await;

    match result {
        Ok(item) => Ok(Response::new(UpdateMerchantStaffResponse {
            status: Some(ok_status()),
            staff: Some(to_staff_item(grpc, item)),
        })),
        Err(err) => match to_business_status(&err) {
            Some(status) => Ok(Response::new(UpdateMerchantStaffResponse {
                status: Some(status),
                ..Default::default()
            })),
            None => Err(to_transport_status(err)),
        },
    }
}

pub async fn disable_merchant_staff(
    grpc: &IdentityState,
    request: Request<SetMerchantStaffStatusRequest>,
) -> Result<Response<SetMerchantStaffStatusResponse>, Status> {
    set_merchant_staff_status(grpc, request, false).await
}

pub async fn enable_merchant_staff(
    grpc: &IdentityState,
    request: Request<SetMerchantStaffStatusRequest>,
) -> Result<Response<SetMerchantStaffStatusResponse>, Status> {
    set_merchant_staff_status(grpc, request, true).await
}

async fn set_merchant_staff_status(
    grpc: &IdentityState,
    request: Request<SetMerchantStaffStatusRequest>,
    enabled: bool,
) -> Result<Response<SetMerchantStaffStatusResponse>, Status> {
    let ip = super::client_ip(request.metadata());
    let user_agent = super::user_agent(request.metadata());
    let input = request.into_inner();
    let shop_id = parse_uuid(&input.shop_id, "店铺编号")?;
    let audit_ctx = AuditContext {
        actor_id: parse_uuid(&input.actor_id, "操作者编号")?,
        ip,
        user_agent,
    };

    let result = staff::set_status(
        &grpc.db,
        &grpc.sessions,
        shop_id,
        &input.staff_id,
        enabled,
        &audit_ctx,
    )
    .await;

    match result {
        Ok(item) => Ok(Response::new(SetMerchantStaffStatusResponse {
            status: Some(ok_status()),
            staff: Some(to_staff_item(grpc, item)),
        })),
        Err(err) => match to_business_status(&err) {
            Some(status) => Ok(Response::new(SetMerchantStaffStatusResponse {
                status: Some(status),
                ..Default::default()
            })),
            None => Err(to_transport_status(err)),
        },
    }
}

pub async fn reset_merchant_staff_password(
    grpc: &IdentityState,
    request: Request<ResetMerchantStaffPasswordRequest>,
) -> Result<Response<ResetMerchantStaffPasswordResponse>, Status> {
    let ip = super::client_ip(request.metadata());
    let user_agent = super::user_agent(request.metadata());
    let input = request.into_inner();
    let shop_id = parse_uuid(&input.shop_id, "店铺编号")?;
    let audit_ctx = AuditContext {
        actor_id: parse_uuid(&input.actor_id, "操作者编号")?,
        ip,
        user_agent,
    };

    let result = staff::reset_password(
        &grpc.db,
        &grpc.sessions,
        shop_id,
        &input.staff_id,
        &input.password,
        &audit_ctx,
    )
    .await;

    match result {
        Ok(()) => Ok(Response::new(ResetMerchantStaffPasswordResponse {
            status: Some(ok_status()),
        })),
        Err(err) => match to_business_status(&err) {
            Some(status) => Ok(Response::new(ResetMerchantStaffPasswordResponse {
                status: Some(status),
            })),
            None => Err(to_transport_status(err)),
        },
    }
}

fn to_staff_item(grpc: &IdentityState, item: StaffListItem) -> MerchantStaffItem {
    let merchant = item.merchant;
    MerchantStaffItem {
        id: merchant.id.to_string(),
        username: merchant.username,
        email: merchant.email,
        role_id: merchant.role_id.to_string(),
        role_code: item.role_code,
        role_name: item.role_name,
        status: item.status,
        must_change_password: merchant.must_change_password,
        avatar_url: avatar::avatar_url(grpc.media.as_ref(), merchant.avatar_key.as_deref()),
        created_at: merchant.created_at.to_rfc3339(),
        updated_at: merchant.updated_at.to_rfc3339(),
    }
}

fn parse_uuid(raw: &str, label: &str) -> Result<Uuid, Status> {
    Uuid::parse_str(raw).map_err(|_| Status::invalid_argument(format!("{label}格式不正确")))
}
