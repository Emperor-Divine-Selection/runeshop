use axum::{
    Extension,
    extract::{Path, State},
};
use common::code::ApiCode;
use common::response::Meta;
use serde::{Deserialize, Serialize};

use crate::{
    grpc::{
        ApplicationStatus as ProtoApplicationStatus, ApproveMerchantApplicationRequest,
        BusinessStatus, GetMerchantApplicationRequest, ListMerchantApplicationsRequest,
        MerchantApplication as ProtoApplication, RejectMerchantApplicationRequest,
    },
    middleware::CurrentUser,
    state::GatewayState,
    transport::error::ApiError,
    transport::extract::{ApiJson, ApiQuery},
    transport::response::Envelope,
};

use super::DEFAULT_PAGE_SIZE;

#[derive(Deserialize)]
pub struct ApplicationListQuery {
    /// `pending` / `approved` / `rejected`；缺省或空串 = 全部
    pub status: Option<String>,
    pub page: Option<u32>,
    pub page_size: Option<u32>,
}

#[derive(Serialize)]
pub struct ApplicationReply {
    pub id: String,
    pub shop_name: String,
    pub username: String,
    pub email: String,
    pub status: String,
    pub review_note: String,
    pub created_at: String,
    /// 空串 = 未审核
    pub reviewed_at: String,
}

/// 待审列表。`data` 只放申请单，分页进 `meta`（§5）。
pub async fn list_applications(
    State(state): State<GatewayState>,
    ApiQuery(query): ApiQuery<ApplicationListQuery>,
) -> Result<Envelope<Vec<ApplicationReply>>, ApiError> {
    let status = match parse_status(query.status.as_deref()) {
        Ok(status) => status,
        Err(message) => return Ok(Envelope::business(invalid_params(message))),
    };

    let mut client = state.identity.clone();

    let reply = client
        .list_merchant_applications(ListMerchantApplicationsRequest {
            status,
            page: query.page.unwrap_or(1),
            page_size: query.page_size.unwrap_or(DEFAULT_PAGE_SIZE),
        })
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

    let meta = Meta {
        total: Some(reply.total),
        page: Some(reply.page as u64),
        page_size: Some(reply.page_size as u64),
    };

    Ok(Envelope::ok_with_meta(
        reply.applications.into_iter().map(to_reply).collect(),
        meta,
    ))
}

/// 单个申请详情；刷新详情页 / 直接打开链接也拿得到。
pub async fn get_application(
    State(state): State<GatewayState>,
    Path(application_id): Path<String>,
) -> Result<Envelope<ApplicationReply>, ApiError> {
    let mut client = state.identity.clone();

    let reply = client
        .get_merchant_application(GetMerchantApplicationRequest { application_id })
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

    let Some(application) = reply.application else {
        return Err(ApiError::internal(
            "身份服务（identity）返回的数据缺少申请单（application）",
        ));
    };

    Ok(Envelope::ok(to_reply(application)))
}

#[derive(Serialize)]
pub struct ApproveReply {
    pub merchant_id: String,
}

/// 审批通过：`reviewer_id` 只能来自 token（§9.1）。
pub async fn approve_application(
    State(state): State<GatewayState>,
    Extension(current): Extension<CurrentUser>,
    Path(application_id): Path<String>,
) -> Result<Envelope<ApproveReply>, ApiError> {
    let mut client = state.identity.clone();

    let reply = client
        .approve_merchant_application(ApproveMerchantApplicationRequest {
            application_id,
            reviewer_id: current.id,
        })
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

    Ok(Envelope::ok(ApproveReply {
        merchant_id: reply.merchant_id,
    }))
}

#[derive(Deserialize)]
pub struct RejectBody {
    pub note: String,
}

/// 审批拒绝：拒绝原因必填（identity 侧校验）。
pub async fn reject_application(
    State(state): State<GatewayState>,
    Extension(current): Extension<CurrentUser>,
    Path(application_id): Path<String>,
    ApiJson(body): ApiJson<RejectBody>,
) -> Result<Envelope<()>, ApiError> {
    let mut client = state.identity.clone();

    let reply = client
        .reject_merchant_application(RejectMerchantApplicationRequest {
            application_id,
            reviewer_id: current.id,
            note: body.note,
        })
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

/// 查询参数里的状态字符串 → proto 枚举。空串 / 缺省 = 全部。
fn parse_status(raw: Option<&str>) -> Result<i32, String> {
    match raw {
        None | Some("") => Ok(ProtoApplicationStatus::Unspecified as i32),
        Some("pending") => Ok(ProtoApplicationStatus::Pending as i32),
        Some("approved") => Ok(ProtoApplicationStatus::Approved as i32),
        Some("rejected") => Ok(ProtoApplicationStatus::Rejected as i32),
        Some(other) => Err(format!(
            "状态值不正确：{other}。只能是 pending（待审核）、approved（已通过）、rejected（已拒绝）"
        )),
    }
}

fn status_label(value: i32) -> &'static str {
    match ProtoApplicationStatus::try_from(value) {
        Ok(ProtoApplicationStatus::Pending) => "pending",
        Ok(ProtoApplicationStatus::Approved) => "approved",
        Ok(ProtoApplicationStatus::Rejected) => "rejected",
        _ => "unspecified",
    }
}

fn to_reply(application: ProtoApplication) -> ApplicationReply {
    ApplicationReply {
        id: application.id,
        shop_name: application.shop_name,
        username: application.username,
        email: application.email,
        status: status_label(application.status).to_owned(),
        review_note: application.review_note,
        created_at: application.created_at,
        reviewed_at: application.reviewed_at,
    }
}

fn invalid_params(message: String) -> BusinessStatus {
    BusinessStatus {
        code: ApiCode::InvalidParams as i32,
        message,
    }
}
