use std::net::IpAddr;

use chrono::{DateTime, FixedOffset};
use sea_orm::{ConnectionTrait, DatabaseConnection};
use serde_json::Value;
use uuid::Uuid;

use crate::model::catalog_audit_logs::Model;
use crate::service::error::ServiceError;
use crate::store::catalog_audit::{self, AuditFilter, NewCatalogAuditLog};

#[derive(Debug)]
pub struct AuditContext {
    pub actor_id: Uuid,
    pub ip: Option<IpAddr>,
    pub user_agent: Option<String>,
}

#[derive(Debug)]
pub struct AuditPage {
    pub items: Vec<Model>,
    pub total: u64,
    pub page: u32,
    pub page_size: u32,
}

#[derive(Debug)]
pub struct AuditQuery {
    pub action: Option<String>,
    pub actor_id: Option<String>,
    pub target_type: Option<String>,
    pub target_id: Option<String>,
    pub from: Option<String>,
    pub to: Option<String>,
    pub page: u32,
    pub page_size: u32,
}

pub async fn record<C: ConnectionTrait>(
    db: &C,
    audit_ctx: &AuditContext,
    action: &str,
    target_type: &str,
    target_id: Uuid,
    detail: Value,
) -> Result<(), ServiceError> {
    catalog_audit::create(
        db,
        NewCatalogAuditLog {
            id: Uuid::now_v7(),
            actor_id: audit_ctx.actor_id,
            action: action.to_owned(),
            target_type: target_type.to_owned(),
            target_id,
            detail,
            ip: audit_ctx.ip.map(|ip| ip.to_string()),
            user_agent: audit_ctx.user_agent.clone(),
        },
    )
    .await?;

    Ok(())
}

pub async fn list(db: &DatabaseConnection, query: AuditQuery) -> Result<AuditPage, ServiceError> {
    let page = query.page.max(1);
    let page_size = query.page_size.clamp(1, 100);
    let actor_id = parse_optional_uuid(query.actor_id, "操作者编号")?;
    let target_id = parse_optional_uuid(query.target_id, "目标编号")?;
    let from = parse_optional_time(query.from, "开始时间")?;
    let to = parse_optional_time(query.to, "结束时间")?;
    if let (Some(from), Some(to)) = (&from, &to) {
        if from > to {
            return Err(ServiceError::InvalidParams(
                "开始时间不能晚于结束时间".to_owned(),
            ));
        }
    }

    let (items, total) = catalog_audit::list_page(
        db,
        AuditFilter {
            actor_id,
            action: normalize(query.action),
            target_type: normalize(query.target_type),
            target_id,
            from,
            to,
            page: page as u64,
            page_size: page_size as u64,
        },
    )
    .await?;

    Ok(AuditPage {
        items,
        total,
        page,
        page_size,
    })
}

fn parse_optional_uuid(raw: Option<String>, label: &str) -> Result<Option<Uuid>, ServiceError> {
    let Some(raw) = normalize(raw) else {
        return Ok(None);
    };

    Uuid::parse_str(&raw)
        .map(Some)
        .map_err(|_| ServiceError::InvalidParams(format!("{label}格式不正确")))
}

fn parse_optional_time(
    raw: Option<String>,
    label: &str,
) -> Result<Option<DateTime<FixedOffset>>, ServiceError> {
    let Some(raw) = normalize(raw) else {
        return Ok(None);
    };

    DateTime::parse_from_rfc3339(&raw)
        .map(Some)
        .map_err(|_| ServiceError::InvalidParams(format!("{label}格式不正确，需要 RFC3339")))
}

fn normalize(raw: Option<String>) -> Option<String> {
    raw.map(|value| value.trim().to_owned())
        .filter(|value| !value.is_empty())
}
