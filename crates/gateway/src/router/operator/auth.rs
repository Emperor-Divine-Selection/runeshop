use super::shared::*;

pub fn routes(state: GatewayState) -> Router<GatewayState> {
    Router::new()
        .route("/operator/auth/login", post(operator::login))
        .route("/operator/auth/logout", post(operator::logout))
        .route(
            "/operator/auth/avatar",
            post(operator::upload_avatar)
                .delete(operator::delete_avatar)
                .layer(DefaultBodyLimit::max(MAX_IMAGE_BYTES))
                .route_layer(middleware::from_fn_with_state(
                    (state.clone(), Role::Operator),
                    auth_middleware,
                )),
        )
        .route(
            "/operator/auth/password",
            post(operator::change_password).route_layer(middleware::from_fn_with_state(
                (state.clone(), Role::Operator),
                auth_middleware,
            )),
        )
        .route(
            "/operator/auth/me",
            // route_layer 只作用在这条路由：login / logout 不能被拦住
            get(operator::me)
                .patch(operator::update_profile)
                .route_layer(middleware::from_fn_with_state(
                    (state.clone(), Role::Operator),
                    auth_middleware,
                )),
        )
}
