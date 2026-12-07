use super::shared::*;

pub fn routes(state: GatewayState) -> Router<GatewayState> {
    Router::new()
        .route(
            "/operator/audit-logs",
            guarded(
                get(operator::list_audit_logs),
                &state,
                permission::operator::AUDIT_VIEW,
            ),
        )
        .route(
            "/operator/catalog-audit-logs",
            guarded(
                get(operator::list_catalog_audit_logs),
                &state,
                permission::operator::AUDIT_VIEW,
            ),
        )
}
