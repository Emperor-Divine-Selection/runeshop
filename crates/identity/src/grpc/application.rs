use tonic::{Request, Response, Status};
use uuid::Uuid;

use crate::model::merchant_applications::Model;
use crate::model::sea_orm_active_enums::ApplicationStatus as DomainStatus;
use crate::service::application::{
    SubmitInput, approve, get, list, list_unactivated_merchants, reject, resend_invite, submit,
};

use super::{
    ApproveMerchantApplicationRequest, ApproveMerchantApplicationResponse,
    GetMerchantApplicationRequest, GetMerchantApplicationResponse, IdentityState,
    ListMerchantApplicationsRequest, ListMerchantApplicationsResponse,
    ListUnactivatedMerchantsRequest, ListUnactivatedMerchantsResponse, MerchantApplication,
    MerchantSummary, RejectMerchantApplicationRequest, RejectMerchantApplicationResponse,
    ResendMerchantInviteRequest, ResendMerchantInviteResponse, SubmitMerchantApplicationRequest,
    SubmitMerchantApplicationResponse, ok_status, to_business_status, to_transport_status,
};

pub async fn submit_merchant_application(
    grpc: &IdentityState,
    request: Request<SubmitMerchantApplicationRequest>,
) -> Result<Response<SubmitMerchantApplicationResponse>, Status> {
    let input = request.into_inner();

    let result = submit(
        &grpc.db,
        SubmitInput {
            shop_name: input.shop_name,
            username: input.username,
            email: input.email,
        },
    )
    .await;

    match result {
        Ok(id) => Ok(Response::new(SubmitMerchantApplicationResponse {
            status: Some(ok_status()),
            id: id.to_string(),
        })),
        Err(err) => match to_business_status(&err) {
            Some(status) => Ok(Response::new(SubmitMerchantApplicationResponse {
                status: Some(status),
                ..Default::default()
            })),
            None => Err(to_transport_status(err)),
        },
    }
}

pub async fn list_merchant_applications(
    grpc: &IdentityState,
    request: Request<ListMerchantApplicationsRequest>,
) -> Result<Response<ListMerchantApplicationsResponse>, Status> {
    let input = request.into_inner();
    let status = parse_status_filter(input.status)?;

    let result = list(
        &grpc.db,
        status,
        Some(input.keyword),
        input.page,
        input.page_size,
    )
    .await;

    match result {
        Ok(page) => Ok(Response::new(ListMerchantApplicationsResponse {
            status: Some(ok_status()),
            applications: page.items.into_iter().map(to_proto_application).collect(),
            total: page.total,
            page: page.page,
            page_size: page.page_size,
        })),
        Err(err) => match to_business_status(&err) {
            Some(status) => Ok(Response::new(ListMerchantApplicationsResponse {
                status: Some(status),
                ..Default::default()
            })),
            None => Err(to_transport_status(err)),
        },
    }
}

pub async fn get_merchant_application(
    grpc: &IdentityState,
    request: Request<GetMerchantApplicationRequest>,
) -> Result<Response<GetMerchantApplicationResponse>, Status> {
    let input = request.into_inner();

    let application_id = Uuid::parse_str(&input.application_id)
        .map_err(|_| Status::invalid_argument("申请编号格式不正确（application_id）"))?;

    match get(&grpc.db, application_id).await {
        Ok(model) => Ok(Response::new(GetMerchantApplicationResponse {
            status: Some(ok_status()),
            application: Some(to_proto_application(model)),
        })),
        Err(err) => match to_business_status(&err) {
            Some(status) => Ok(Response::new(GetMerchantApplicationResponse {
                status: Some(status),
                ..Default::default()
            })),
            None => Err(to_transport_status(err)),
        },
    }
}

/// UNSPECIFIED = 全部；非法值走传输层 400。
fn parse_status_filter(value: i32) -> Result<Option<DomainStatus>, Status> {
    match super::ApplicationStatus::try_from(value) {
        Ok(super::ApplicationStatus::Unspecified) => Ok(None),
        Ok(super::ApplicationStatus::Pending) => Ok(Some(DomainStatus::Pending)),
        Ok(super::ApplicationStatus::Approved) => Ok(Some(DomainStatus::Approved)),
        Ok(super::ApplicationStatus::Rejected) => Ok(Some(DomainStatus::Rejected)),
        Err(_) => Err(Status::invalid_argument("状态值不正确")),
    }
}

fn to_proto_status(status: DomainStatus) -> i32 {
    match status {
        DomainStatus::Pending => super::ApplicationStatus::Pending as i32,
        DomainStatus::Approved => super::ApplicationStatus::Approved as i32,
        DomainStatus::Rejected => super::ApplicationStatus::Rejected as i32,
    }
}

fn to_proto_application(model: Model) -> MerchantApplication {
    MerchantApplication {
        id: model.id.to_string(),
        shop_name: model.shop_name,
        username: model.username,
        email: model.email,
        status: to_proto_status(model.status),
        review_note: model.review_note.unwrap_or_default(),
        created_at: model.created_at.to_rfc3339(),
        reviewed_at: model
            .reviewed_at
            .map(|t| t.to_rfc3339())
            .unwrap_or_default(),
    }
}

pub async fn approve_merchant_application(
    grpc: &IdentityState,
    request: Request<ApproveMerchantApplicationRequest>,
) -> Result<Response<ApproveMerchantApplicationResponse>, Status> {
    let ip = super::client_ip(request.metadata());
    let user_agent = super::user_agent(request.metadata());
    let input = request.into_inner();

    let application_id = Uuid::parse_str(&input.application_id)
        .map_err(|_| Status::invalid_argument("申请编号格式不正确（application_id）"))?;
    let reviewer_id = Uuid::parse_str(&input.reviewer_id)
        .map_err(|_| Status::invalid_argument("审核人编号格式不正确（reviewer_id）"))?;

    let audit_ctx = crate::service::role::AuditContext {
        actor_id: reviewer_id,
        ip,
        user_agent,
    };

    let result = approve(
        &grpc.db,
        &grpc.setup_tokens,
        &grpc.mailer,
        &grpc.merchant_app_url,
        application_id,
        reviewer_id,
        &audit_ctx,
    )
    .await;

    match result {
        Ok(merchant_id) => Ok(Response::new(ApproveMerchantApplicationResponse {
            status: Some(ok_status()),
            merchant_id: merchant_id.to_string(),
        })),
        Err(err) => match to_business_status(&err) {
            Some(status) => Ok(Response::new(ApproveMerchantApplicationResponse {
                status: Some(status),
                ..Default::default()
            })),
            None => Err(to_transport_status(err)),
        },
    }
}

pub async fn reject_merchant_application(
    grpc: &IdentityState,
    request: Request<RejectMerchantApplicationRequest>,
) -> Result<Response<RejectMerchantApplicationResponse>, Status> {
    let ip = super::client_ip(request.metadata());
    let user_agent = super::user_agent(request.metadata());
    let input = request.into_inner();

    let application_id = Uuid::parse_str(&input.application_id)
        .map_err(|_| Status::invalid_argument("申请编号格式不正确（application_id）"))?;
    let reviewer_id = Uuid::parse_str(&input.reviewer_id)
        .map_err(|_| Status::invalid_argument("审核人编号格式不正确（reviewer_id）"))?;

    let audit_ctx = crate::service::role::AuditContext {
        actor_id: reviewer_id,
        ip,
        user_agent,
    };

    let result = reject(
        &grpc.db,
        application_id,
        reviewer_id,
        input.note,
        &audit_ctx,
    )
    .await;

    match result {
        Ok(()) => Ok(Response::new(RejectMerchantApplicationResponse {
            status: Some(ok_status()),
        })),
        Err(err) => match to_business_status(&err) {
            Some(status) => Ok(Response::new(RejectMerchantApplicationResponse {
                status: Some(status),
            })),
            None => Err(to_transport_status(err)),
        },
    }
}

pub async fn list_unactivated_merchants_rpc(
    grpc: &IdentityState,
    request: Request<ListUnactivatedMerchantsRequest>,
) -> Result<Response<ListUnactivatedMerchantsResponse>, Status> {
    let input = request.into_inner();

    let result = list_unactivated_merchants(&grpc.db, input.page, input.page_size).await;

    match result {
        Ok(page) => Ok(Response::new(ListUnactivatedMerchantsResponse {
            status: Some(ok_status()),
            merchants: page
                .items
                .into_iter()
                .map(|merchant| MerchantSummary {
                    id: merchant.id.to_string(),
                    shop_name: merchant.shop_name,
                    username: merchant.username,
                    email: merchant.email,
                    created_at: merchant.created_at.to_rfc3339(),
                })
                .collect(),
            total: page.total,
            page: page.page,
            page_size: page.page_size,
        })),
        Err(err) => match to_business_status(&err) {
            Some(status) => Ok(Response::new(ListUnactivatedMerchantsResponse {
                status: Some(status),
                ..Default::default()
            })),
            None => Err(to_transport_status(err)),
        },
    }
}

pub async fn resend_merchant_invite(
    grpc: &IdentityState,
    request: Request<ResendMerchantInviteRequest>,
) -> Result<Response<ResendMerchantInviteResponse>, Status> {
    let audit_ctx = super::audit_context(request.metadata())?;
    let input = request.into_inner();

    let merchant_id = Uuid::parse_str(&input.merchant_id)
        .map_err(|_| Status::invalid_argument("商户编号格式不正确（merchant_id）"))?;

    let result = resend_invite(
        &grpc.db,
        &grpc.setup_tokens,
        &grpc.mailer,
        &grpc.merchant_app_url,
        merchant_id,
        &audit_ctx,
    )
    .await;

    match result {
        Ok(()) => Ok(Response::new(ResendMerchantInviteResponse {
            status: Some(ok_status()),
        })),
        Err(err) => match to_business_status(&err) {
            Some(status) => Ok(Response::new(ResendMerchantInviteResponse {
                status: Some(status),
            })),
            None => Err(to_transport_status(err)),
        },
    }
}
