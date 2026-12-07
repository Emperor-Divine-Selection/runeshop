use super::shared::*;

pub fn routes(state: GatewayState) -> Router<GatewayState> {
    Router::new()
        .route(
            "/operator/shops",
            guarded(
                get(operator::list_shops),
                &state,
                permission::operator::SHOP_VIEW,
            ),
        )
        .route(
            "/operator/shops/{id}",
            guarded(
                get(operator::get_shop),
                &state,
                permission::operator::SHOP_VIEW,
            ),
        )
        .route(
            "/operator/shops/{id}/freeze",
            guarded(
                post(operator::freeze_shop),
                &state,
                permission::operator::SHOP_FREEZE,
            ),
        )
        .route(
            "/operator/shops/{id}/unfreeze",
            guarded(
                post(operator::unfreeze_shop),
                &state,
                permission::operator::SHOP_UNFREEZE,
            ),
        )
}
