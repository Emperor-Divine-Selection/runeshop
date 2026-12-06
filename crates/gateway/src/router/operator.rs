use axum::{
    Router,
    extract::DefaultBodyLimit,
    middleware,
    routing::{MethodRouter, delete, get, patch, post},
};
use common::role::Role;

use crate::handler::operator;
use crate::middleware::auth::auth_middleware;
use crate::middleware::permission::require_permission;
use crate::state::GatewayState;
use crate::transport::extract::MAX_IMAGE_BYTES;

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
        .route(
            "/operator/merchant-applications",
            guarded(
                get(operator::list_applications),
                &state,
                "merchant_application.list",
            ),
        )
        .route(
            "/operator/merchant-applications/{id}",
            guarded(
                get(operator::get_application),
                &state,
                "merchant_application.list",
            ),
        )
        .route(
            "/operator/merchant-applications/{id}/approve",
            guarded(
                post(operator::approve_application),
                &state,
                "merchant_application.review",
            ),
        )
        .route(
            "/operator/merchant-applications/{id}/reject",
            guarded(
                post(operator::reject_application),
                &state,
                "merchant_application.review",
            ),
        )
        .route(
            "/operator/merchants/unactivated",
            guarded(
                get(operator::list_unactivated_merchants),
                &state,
                "merchant_application.list",
            ),
        )
        .route(
            "/operator/merchants",
            guarded(get(operator::list_merchants), &state, "merchant.list"),
        )
        .route(
            "/operator/merchants/{id}/resend-invite",
            guarded(
                post(operator::resend_invite),
                &state,
                "merchant_application.review",
            ),
        )
        .route(
            "/operator/shops",
            guarded(get(operator::list_shops), &state, "shop.list"),
        )
        .route(
            "/operator/shops/{id}",
            guarded(get(operator::get_shop), &state, "shop.list"),
        )
        .route(
            "/operator/shops/{id}/freeze",
            guarded(post(operator::freeze_shop), &state, "shop.manage"),
        )
        .route(
            "/operator/shops/{id}/unfreeze",
            guarded(post(operator::unfreeze_shop), &state, "shop.manage"),
        )
        .route(
            "/operator/categories",
            guarded(
                get(operator::list_categories).post(operator::create_category),
                &state,
                "category.manage",
            ),
        )
        .route(
            "/operator/categories/{id}",
            guarded(
                patch(operator::update_category).delete(operator::delete_category),
                &state,
                "category.manage",
            ),
        )
        .route(
            "/operator/categories/{id}/move",
            guarded(post(operator::move_category), &state, "category.manage"),
        )
        .route(
            "/operator/categories/{id}/enable",
            guarded(post(operator::enable_category), &state, "category.manage"),
        )
        .route(
            "/operator/categories/{id}/disable",
            guarded(post(operator::disable_category), &state, "category.manage"),
        )
        .route(
            "/operator/brands",
            guarded(
                get(operator::list_brands).post(operator::create_brand),
                &state,
                "brand.manage",
            ),
        )
        .route(
            "/operator/brands/logo",
            guarded(
                post(operator::upload_brand_logo).layer(DefaultBodyLimit::max(MAX_IMAGE_BYTES)),
                &state,
                "brand.manage",
            ),
        )
        .route(
            "/operator/brands/{id}",
            guarded(
                patch(operator::update_brand).delete(operator::delete_brand),
                &state,
                "brand.manage",
            ),
        )
        .route(
            "/operator/brands/{id}/enable",
            guarded(post(operator::enable_brand), &state, "brand.manage"),
        )
        .route(
            "/operator/brands/{id}/disable",
            guarded(post(operator::disable_brand), &state, "brand.manage"),
        )
        .route(
            "/operator/spec-groups",
            guarded(
                get(operator::list_spec_groups).post(operator::create_spec_group),
                &state,
                "spec.manage",
            ),
        )
        .route(
            "/operator/spec-groups/{id}",
            guarded(
                patch(operator::update_spec_group).delete(operator::delete_spec_group),
                &state,
                "spec.manage",
            ),
        )
        .route(
            "/operator/spec-groups/{id}/values",
            guarded(post(operator::create_spec_value), &state, "spec.manage"),
        )
        .route(
            "/operator/spec-values/{id}",
            guarded(
                patch(operator::update_spec_value).delete(operator::delete_spec_value),
                &state,
                "spec.manage",
            ),
        )
        .route(
            "/operator/categories/{id}/attributes",
            guarded(
                get(operator::list_attributes).post(operator::create_attribute),
                &state,
                "attribute.manage",
            ),
        )
        .route(
            "/operator/attributes/{id}",
            guarded(
                patch(operator::update_attribute).delete(operator::delete_attribute),
                &state,
                "attribute.manage",
            ),
        )
        .route(
            "/operator/attributes/{id}/options",
            guarded(
                post(operator::create_attribute_option),
                &state,
                "attribute.manage",
            ),
        )
        .route(
            "/operator/attribute-options/{id}",
            guarded(
                patch(operator::update_attribute_option).delete(operator::delete_attribute_option),
                &state,
                "attribute.manage",
            ),
        )
}

/// 运营端受保护路由：认证 + 权限两层。
///
/// 顺序不能反 —— axum 的 layer 是「后加的先跑」，auth 必须在 permission 外层，
/// 否则 permission 拿不到 auth 注入的 CurrentUser（会当场返 500，不会静默放行）。
fn guarded(
    route: MethodRouter<GatewayState>,
    state: &GatewayState,
    permission: &'static str,
) -> MethodRouter<GatewayState> {
    route
        .route_layer(middleware::from_fn_with_state(
            (state.clone(), permission),
            require_permission,
        ))
        .route_layer(middleware::from_fn_with_state(
            (state.clone(), Role::Operator),
            auth_middleware,
        ))
}
