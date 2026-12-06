use axum::{Extension, extract::State};
use common::response::Meta;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::common::fetch_shop_id;
use crate::{
    grpc::{AuditLogItem, ListMerchantAuditLogsRequest},
    middleware::CurrentUser,
    state::GatewayState,
    transport::error::ApiError,
    transport::extract::ApiQuery,
    transport::response::Envelope,
};

#[derive(Deserialize)]
pub struct AuditLogQuery {
    #[serde(default)]
    pub action: String,
    #[serde(default)]
    pub actor_id: String,
    #[serde(default)]
    pub target_type: String,
    #[serde(default)]
    pub target_id: String,
    #[serde(default)]
    pub from: String,
    #[serde(default)]
    pub to: String,
    #[serde(default = "default_page")]
    pub page: u32,
    #[serde(default = "default_page_size")]
    pub page_size: u32,
}

#[derive(Serialize)]
pub struct AuditLogReply {
    pub id: String,
    pub scope: String,
    pub shop_id: String,
    pub actor_id: String,
    pub action: String,
    pub target_type: String,
    pub target_id: String,
    pub detail: Value,
    pub ip: String,
    pub user_agent: String,
    pub created_at: String,
}

fn default_page() -> u32 {
    1
}

fn default_page_size() -> u32 {
    20
}

pub async fn list_audit_logs(
    State(state): State<GatewayState>,
    Extension(current): Extension<CurrentUser>,
    ApiQuery(query): ApiQuery<AuditLogQuery>,
) -> Result<Envelope<Vec<AuditLogReply>>, ApiError> {
    let shop_id = match fetch_shop_id(&state, &current).await? {
        Ok(shop_id) => shop_id,
        Err(status) => return Ok(Envelope::business(status)),
    };

    let reply = state
        .identity
        .clone()
        .list_merchant_audit_logs(tonic::Request::new(ListMerchantAuditLogsRequest {
            shop_id,
            action: query.action,
            actor_id: query.actor_id,
            target_type: query.target_type,
            target_id: query.target_id,
            from: query.from,
            to: query.to,
            page: query.page,
            page_size: query.page_size,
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

    let meta = Meta {
        total: Some(reply.total),
        page: Some(reply.page as u64),
        page_size: Some(reply.page_size as u64),
    };

    let logs = reply
        .logs
        .into_iter()
        .map(to_audit_reply)
        .collect::<Result<Vec<_>, _>>()?;

    Ok(Envelope::ok_with_meta(logs, meta))
}

fn to_audit_reply(log: AuditLogItem) -> Result<AuditLogReply, ApiError> {
    let detail = serde_json::from_str(&log.detail)
        .map_err(|_| ApiError::internal("审计日志的 detail 不是合法 JSON"))?;

    Ok(AuditLogReply {
        id: log.id,
        scope: log.scope,
        shop_id: log.shop_id,
        actor_id: log.actor_id,
        action: log.action,
        target_type: log.target_type,
        target_id: log.target_id,
        detail,
        ip: log.ip,
        user_agent: log.user_agent,
        created_at: log.created_at,
    })
}
