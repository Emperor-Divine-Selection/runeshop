pub mod customer;
pub mod merchant;
pub mod operator;
pub mod public;

use crate::middleware::rate_limit::rate_limit;
use crate::middleware::security::{csrf_fallback, security_headers};
use crate::state::GatewayState;
use axum::{Router, middleware, routing::get};

pub fn app(state: GatewayState) -> Router {
    Router::new()
        .route("/healthz", get(|| async { "ok" }))
        .merge(customer::routes(state.clone()))
        .merge(merchant::routes(state.clone()))
        .merge(operator::routes(state.clone()))
        .merge(public::routes(state.clone()))
        .layer(middleware::from_fn(csrf_fallback))
        .layer(middleware::from_fn_with_state(state.clone(), rate_limit))
        .layer(middleware::from_fn(security_headers))
        .with_state(state)
}
