pub use axum::middleware;
pub use common::role::Role;

pub use crate::middleware::auth::auth_middleware;
use crate::middleware::permission::require_permission;

pub use crate::handler::operator;
pub use crate::state::GatewayState;
pub use crate::transport::extract::MAX_IMAGE_BYTES;
pub use axum::{
    Router,
    extract::DefaultBodyLimit,
    routing::{MethodRouter, delete, get, patch, post},
};
pub use common::permission;

/// 运营端受保护路由：认证 + 权限两层。
///
/// 顺序不能反 —— axum 的 layer 是「后加的先跑」，auth 必须在 permission 外层，
/// 否则 permission 拿不到 auth 注入的 CurrentUser（会当场返 500，不会静默放行）。
pub fn guarded(
    route: MethodRouter<GatewayState>,
    state: &GatewayState,
    permission: &'static str,
) -> MethodRouter<GatewayState> {
    guarded_many(route, state, &[permission])
}

/// 需要同时具备多个权限时使用；所有权限都在 auth 内层。
pub fn guarded_many(
    route: MethodRouter<GatewayState>,
    state: &GatewayState,
    permissions: &[&'static str],
) -> MethodRouter<GatewayState> {
    let mut route = route;
    for permission in permissions {
        route = route.route_layer(middleware::from_fn_with_state(
            (state.clone(), *permission),
            require_permission,
        ));
    }

    route.route_layer(middleware::from_fn_with_state(
        (state.clone(), Role::Operator),
        auth_middleware,
    ))
}
