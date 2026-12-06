use axum::extract::State;
use common::response::Meta;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::{
    grpc::catalog::{CatalogAuditLogItem, ListCatalogAuditLogsRequest},
    state::GatewayState,
    transport::error::ApiError,
    transport::extract::ApiQuery,
    transport::response::Envelope,
};

#[derive(Deserialize)]
pub struct CatalogAuditLogQuery {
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
pub struct CatalogAuditLogReply {
    pub id: String,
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
    super::DEFAULT_PAGE_SIZE
}

pub async fn list_catalog_audit_logs(
    State(state): State<GatewayState>,
    ApiQuery(query): ApiQuery<CatalogAuditLogQuery>,
) -> Result<Envelope<Vec<CatalogAuditLogReply>>, ApiError> {
    let reply = state
        .catalog
        .clone()
        .list_catalog_audit_logs(tonic::Request::new(ListCatalogAuditLogsRequest {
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
            "商品服务（catalog）返回的数据缺少状态字段（status）",
        ));
    };
    if status.code != 0 {
        return Ok(Envelope::business(crate::grpc::BusinessStatus {
            code: status.code,
            message: status.message,
        }));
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

fn to_audit_reply(log: CatalogAuditLogItem) -> Result<CatalogAuditLogReply, ApiError> {
    let detail = serde_json::from_str(&log.detail)
        .map_err(|_| ApiError::internal("内容审计日志的 detail 不是合法 JSON"))?;

    Ok(CatalogAuditLogReply {
        id: log.id,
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
