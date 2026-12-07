use super::shared::*;

pub fn routes(state: GatewayState) -> Router<GatewayState> {
    Router::new()
        .route(
            "/operator/merchant-applications",
            guarded(
                get(operator::list_applications),
                &state,
                permission::operator::MERCHANT_APPLICATION_LIST,
            ),
        )
        .route(
            "/operator/merchant-applications/{id}",
            guarded(
                get(operator::get_application),
                &state,
                permission::operator::MERCHANT_APPLICATION_LIST,
            ),
        )
        .route(
            "/operator/merchant-applications/{id}/approve",
            guarded(
                post(operator::approve_application),
                &state,
                permission::operator::MERCHANT_APPLICATION_REVIEW,
            ),
        )
        .route(
            "/operator/merchant-applications/{id}/reject",
            guarded(
                post(operator::reject_application),
                &state,
                permission::operator::MERCHANT_APPLICATION_REVIEW,
            ),
        )
}
