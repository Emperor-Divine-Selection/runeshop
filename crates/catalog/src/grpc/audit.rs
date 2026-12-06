use tonic::{Request, Response, Status};

use super::common::{non_empty, ok_status, to_business_status, to_transport_status};
use super::{CatalogAuditLogItem, ListCatalogAuditLogsRequest, ListCatalogAuditLogsResponse};
use crate::model::catalog_audit_logs::Model as CatalogAuditLogModel;
use crate::service::audit;
use crate::state::CatalogState;

pub async fn list_catalog_audit_logs(
    state: &CatalogState,
    request: Request<ListCatalogAuditLogsRequest>,
) -> Result<Response<ListCatalogAuditLogsResponse>, Status> {
    let input = request.into_inner();
    let query = audit::AuditQuery {
        action: non_empty(input.action),
        actor_id: non_empty(input.actor_id),
        target_type: non_empty(input.target_type),
        target_id: non_empty(input.target_id),
        from: non_empty(input.from),
        to: non_empty(input.to),
        page: input.page,
        page_size: input.page_size,
    };

    match audit::list(&state.db, query).await {
        Ok(page) => Ok(Response::new(ListCatalogAuditLogsResponse {
            status: Some(ok_status()),
            logs: page.items.into_iter().map(to_audit_item).collect(),
            total: page.total,
            page: page.page,
            page_size: page.page_size,
        })),
        Err(err) => match to_business_status(&err) {
            Some(status) => Ok(Response::new(ListCatalogAuditLogsResponse {
                status: Some(status),
                ..Default::default()
            })),
            None => Err(to_transport_status(err)),
        },
    }
}

fn to_audit_item(log: CatalogAuditLogModel) -> CatalogAuditLogItem {
    CatalogAuditLogItem {
        id: log.id.to_string(),
        actor_id: log.actor_id.to_string(),
        action: log.action,
        target_type: log.target_type,
        target_id: log.target_id.to_string(),
        detail: log.detail.to_string(),
        ip: log.ip.unwrap_or_default(),
        user_agent: log.user_agent.unwrap_or_default(),
        created_at: log.created_at.to_rfc3339(),
    }
}
