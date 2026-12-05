use axum::{Router, routing::get};

use crate::handler::public;
use crate::state::GatewayState;

pub fn routes(_state: GatewayState) -> Router<GatewayState> {
    Router::new()
        .route("/products", get(public::list_products))
        .route("/products/{id}", get(public::get_product))
}
