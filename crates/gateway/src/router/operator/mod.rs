mod account;
mod application;
mod audit;
mod auth;
mod catalog;
mod merchant;
mod product;
mod shared;
mod shop;

use crate::state::GatewayState;
use axum::Router;

pub fn routes(state: GatewayState) -> Router<GatewayState> {
    Router::new()
        .merge(auth::routes(state.clone()))
        .merge(application::routes(state.clone()))
        .merge(merchant::routes(state.clone()))
        .merge(shop::routes(state.clone()))
        .merge(catalog::routes(state.clone()))
        .merge(account::routes(state.clone()))
        .merge(product::routes(state.clone()))
        .merge(audit::routes(state))
}
