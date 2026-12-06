use tonic::{Request, Response, Status};
use uuid::Uuid;

use crate::model::audit_logs::Model as AuditModel;
use crate::model::sea_orm_active_enums::PermissionScope;
use crate::service::audit;

use super::{
    AuditLogItem, IdentityState, ListAuditLogsRequest, ListAuditLogsResponse,
    ListMerchantAuditLogsRequest, ok_status, to_business_status, to_transport_status,
};

pub async fn list_operator_audit_logs(
    grpc: &IdentityState,
    request: Request<ListAuditLogsRequest>,
) -> Result<Response<ListAuditLogsResponse>, Status> {
    let input = request.into_inner();
    let query = audit::AuditQuery {
        action: non_empty(input.action),
        actor_id: non_empty(input.actor_id),
        shop_id: non_empty(input.shop_id),
        target_type: non_empty(input.target_type),
        target_id: non_empty(input.target_id),
        from: non_empty(input.from),
        to: non_empty(input.to),
        page: input.page,
        page_size: input.page_size,
    };

    match audit::list_operator(&grpc.db, query).await {
        Ok(page) => Ok(Response::new(ListAuditLogsResponse {
            status: Some(ok_status()),
            logs: page.items.into_iter().map(to_audit_item).collect(),
            total: page.total,
            page: page.page,
            page_size: page.page_size,
        })),
        Err(err) => match to_business_status(&err) {
            Some(status) => Ok(Response::new(ListAuditLogsResponse {
                status: Some(status),
                ..Default::default()
            })),
            None => Err(to_transport_status(err)),
        },
    }
}

pub async fn list_merchant_audit_logs(
    grpc: &IdentityState,
    request: Request<ListMerchantAuditLogsRequest>,
) -> Result<Response<ListAuditLogsResponse>, Status> {
    let input = request.into_inner();
    let shop_id = Uuid::parse_str(&input.shop_id)
        .map_err(|_| Status::invalid_argument("店铺编号格式不正确（shop_id）"))?;
    let query = audit::AuditQuery {
        action: non_empty(input.action),
        actor_id: non_empty(input.actor_id),
        shop_id: None,
        target_type: non_empty(input.target_type),
        target_id: non_empty(input.target_id),
        from: non_empty(input.from),
        to: non_empty(input.to),
        page: input.page,
        page_size: input.page_size,
    };

    match audit::list_merchant(&grpc.db, shop_id, query).await {
        Ok(page) => Ok(Response::new(ListAuditLogsResponse {
            status: Some(ok_status()),
            logs: page.items.into_iter().map(to_audit_item).collect(),
            total: page.total,
            page: page.page,
            page_size: page.page_size,
        })),
        Err(err) => match to_business_status(&err) {
            Some(status) => Ok(Response::new(ListAuditLogsResponse {
                status: Some(status),
                ..Default::default()
            })),
            None => Err(to_transport_status(err)),
        },
    }
}

fn to_audit_item(log: AuditModel) -> AuditLogItem {
    AuditLogItem {
        id: log.id.to_string(),
        scope: scope_label(log.scope).to_owned(),
        shop_id: log.shop_id.map(|id| id.to_string()).unwrap_or_default(),
        actor_id: log.actor_id.to_string(),
        action: log.action,
        target_type: log.target_type,
        target_id: log.target_id.map(|id| id.to_string()).unwrap_or_default(),
        detail: log.detail.to_string(),
        ip: log.ip.unwrap_or_default(),
        user_agent: log.user_agent.unwrap_or_default(),
        created_at: log.created_at.to_rfc3339(),
    }
}

fn scope_label(scope: PermissionScope) -> &'static str {
    match scope {
        PermissionScope::Merchant => "merchant",
        PermissionScope::Operator => "operator",
    }
}

fn non_empty(value: String) -> Option<String> {
    if value.is_empty() { None } else { Some(value) }
}
