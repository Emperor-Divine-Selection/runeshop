use std::net::IpAddr;

use sea_orm::{ConnectionTrait, DatabaseConnection};
use serde_json::Value;
use uuid::Uuid;

use crate::model::catalog_audit_logs::Model;
use crate::service::error::ServiceError;
use crate::store::catalog_audit::{self, NewCatalogAuditLog};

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

pub async fn list(
    db: &DatabaseConnection,
    action: Option<String>,
    page: u32,
    page_size: u32,
) -> Result<AuditPage, ServiceError> {
    let page = page.max(1);
    let page_size = page_size.clamp(1, 100);

    let (items, total) =
        catalog_audit::list_page(db, action, page as u64, page_size as u64).await?;

    Ok(AuditPage {
        items,
        total,
        page,
        page_size,
    })
}
