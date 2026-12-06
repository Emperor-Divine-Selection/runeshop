use axum::{
    Router,
    extract::DefaultBodyLimit,
    middleware,
    routing::{MethodRouter, delete, get, patch, post, put},
};
use common::{permission, role::Role};

use crate::handler::merchant;
use crate::middleware::auth::auth_middleware;
use crate::middleware::permission::require_permission;
use crate::state::GatewayState;
use crate::transport::extract::MAX_IMAGE_BYTES;

pub fn routes(state: GatewayState) -> Router<GatewayState> {
    Router::new()
        .route("/merchant/auth/login", post(merchant::login))
        .route("/merchant/auth/logout", post(merchant::logout))
        .route(
            "/merchant/products",
            guarded(
                get(merchant::list_products),
                &state,
                permission::merchant::PRODUCT_VIEW,
            )
            .merge(guarded_many(
                post(merchant::create_product),
                &state,
                &[
                    permission::merchant::PRODUCT_CREATE,
                    permission::merchant::PRODUCT_PRICE_EDIT,
                ],
            )),
        )
        .route(
            "/merchant/products/{id}",
            guarded(
                get(merchant::get_product),
                &state,
                permission::merchant::PRODUCT_VIEW,
            )
            .merge(guarded(
                patch(merchant::update_product),
                &state,
                permission::merchant::PRODUCT_EDIT,
            )),
        )
        .route(
            "/merchant/products/{id}/attributes",
            guarded(
                patch(merchant::replace_product_attributes),
                &state,
                permission::merchant::PRODUCT_ATTRIBUTES_MANAGE,
            ),
        )
        .route(
            "/merchant/products/{id}/images",
            guarded(
                put(merchant::replace_product_images),
                &state,
                permission::merchant::PRODUCT_IMAGES_MANAGE,
            ),
        )
        .route(
            "/merchant/products/{id}/skus",
            guarded_many(
                post(merchant::add_product_sku),
                &state,
                &[
                    permission::merchant::PRODUCT_SKU_MANAGE,
                    permission::merchant::PRODUCT_PRICE_EDIT,
                ],
            ),
        )
        .route(
            "/merchant/skus/{id}",
            guarded(
                patch(merchant::update_product_sku),
                &state,
                permission::merchant::PRODUCT_SKU_MANAGE,
            )
            .merge(guarded(
                delete(merchant::delete_product_sku),
                &state,
                permission::merchant::PRODUCT_SKU_MANAGE,
            )),
        )
        .route(
            "/merchant/skus/{id}/price",
            guarded(
                patch(merchant::update_product_sku_price),
                &state,
                permission::merchant::PRODUCT_PRICE_EDIT,
            ),
        )
        .route(
            "/merchant/products/{id}/archive",
            guarded(
                post(merchant::archive_product),
                &state,
                permission::merchant::PRODUCT_ARCHIVE,
            ),
        )
        .route(
            "/merchant/products/{id}/restore",
            guarded(
                post(merchant::restore_product),
                &state,
                permission::merchant::PRODUCT_RESTORE,
            ),
        )
        .route(
            "/merchant/products/{id}/publish",
            guarded(
                post(merchant::publish_product),
                &state,
                permission::merchant::PRODUCT_PUBLISH,
            ),
        )
        .route(
            "/merchant/products/{id}/off-shelf",
            guarded(
                post(merchant::off_shelf_product),
                &state,
                permission::merchant::PRODUCT_OFF_SHELF,
            ),
        )
        .route(
            "/merchant/products/images",
            guarded(
                post(merchant::upload_product_image).layer(DefaultBodyLimit::max(MAX_IMAGE_BYTES)),
                &state,
                permission::merchant::PRODUCT_IMAGES_MANAGE,
            ),
        )
        .route(
            "/merchant/categories",
            guarded(
                get(merchant::list_categories),
                &state,
                permission::merchant::CATEGORY_VIEW,
            ),
        )
        .route(
            "/merchant/categories/{id}/attributes",
            guarded(
                get(merchant::list_attributes),
                &state,
                permission::merchant::ATTRIBUTE_VIEW,
            ),
        )
        .route(
            "/merchant/brands",
            guarded(
                get(merchant::list_brands),
                &state,
                permission::merchant::BRAND_VIEW,
            ),
        )
        .route(
            "/merchant/spec-groups",
            guarded(
                get(merchant::list_spec_groups),
                &state,
                permission::merchant::SPEC_VIEW,
            ),
        )
        .route(
            "/merchant/permissions",
            guarded(
                get(merchant::list_permissions),
                &state,
                permission::merchant::STAFF_ROLE_MANAGE,
            ),
        )
        .route(
            "/merchant/roles",
            guarded(
                get(merchant::list_roles),
                &state,
                permission::merchant::STAFF_ROLE_MANAGE,
            )
            .merge(guarded(
                post(merchant::create_role),
                &state,
                permission::merchant::STAFF_ROLE_MANAGE,
            )),
        )
        .route(
            "/merchant/roles/{id}",
            guarded(
                patch(merchant::update_role),
                &state,
                permission::merchant::STAFF_ROLE_MANAGE,
            )
            .merge(guarded(
                delete(merchant::delete_role),
                &state,
                permission::merchant::STAFF_ROLE_MANAGE,
            )),
        )
        .route(
            "/merchant/audit-logs",
            guarded(
                get(merchant::list_audit_logs),
                &state,
                permission::merchant::AUDIT_VIEW,
            ),
        )
        .route(
            "/merchant/staff",
            guarded(
                get(merchant::list_staff),
                &state,
                permission::merchant::STAFF_VIEW,
            )
            .merge(guarded(
                post(merchant::create_staff),
                &state,
                permission::merchant::STAFF_ACCOUNT_MANAGE,
            )),
        )
        .route(
            "/merchant/staff/{id}",
            guarded(
                patch(merchant::update_staff),
                &state,
                permission::merchant::STAFF_ACCOUNT_MANAGE,
            ),
        )
        .route(
            "/merchant/staff/{id}/disable",
            guarded(
                post(merchant::disable_staff),
                &state,
                permission::merchant::STAFF_ACCOUNT_MANAGE,
            ),
        )
        .route(
            "/merchant/staff/{id}/enable",
            guarded(
                post(merchant::enable_staff),
                &state,
                permission::merchant::STAFF_ACCOUNT_MANAGE,
            ),
        )
        .route(
            "/merchant/staff/{id}/reset-password",
            guarded(
                post(merchant::reset_password),
                &state,
                permission::merchant::STAFF_ACCOUNT_MANAGE,
            ),
        )
        .route(
            "/merchant/auth/avatar",
            post(merchant::upload_avatar)
                .delete(merchant::delete_avatar)
                .layer(DefaultBodyLimit::max(MAX_IMAGE_BYTES))
                .route_layer(middleware::from_fn_with_state(
                    (state.clone(), Role::Merchant),
                    auth_middleware,
                )),
        )
        .route(
            "/merchant/shop",
            guarded(
                get(merchant::get_shop),
                &state,
                permission::merchant::SHOP_PROFILE_VIEW,
            )
            .merge(guarded(
                patch(merchant::update_shop),
                &state,
                permission::merchant::SHOP_PROFILE_EDIT,
            )),
        )
        .route(
            "/merchant/shop/logo",
            guarded(
                post(merchant::upload_logo).layer(DefaultBodyLimit::max(MAX_IMAGE_BYTES)),
                &state,
                permission::merchant::SHOP_LOGO_MANAGE,
            ),
        )
        .route(
            "/merchant/auth/password",
            post(merchant::change_password).route_layer(middleware::from_fn_with_state(
                (state.clone(), Role::Merchant),
                auth_middleware,
            )),
        )
        // 入驻申请是公开接口：申请人还没有商户账号（§11.4）
        .route("/merchant/applications", post(merchant::submit_application))
        // 邀请链接设密：token 是凭据，同样不挂 auth
        .route(
            "/merchant/auth/setup-password",
            post(merchant::setup_password),
        )
        .route(
            "/merchant/auth/me",
            // route_layer 只作用在这条路由：login / logout 不能被拦住
            get(merchant::me)
                .patch(merchant::update_profile)
                .route_layer(middleware::from_fn_with_state(
                    (state.clone(), Role::Merchant),
                    auth_middleware,
                )),
        )
}

/// 给单个 HTTP 方法挂认证 + 权限。
///
/// 同一个路径的 GET / POST 需要不同权限时，分别 guarded 再 `merge`：
/// `MethodRouter::route_layer` 只包住它前面已经加进去的方法，直接链式调用会把
/// 后加的权限层也套到前面的方法上。
fn guarded(
    route: MethodRouter<GatewayState>,
    state: &GatewayState,
    permission: &'static str,
) -> MethodRouter<GatewayState> {
    guarded_many(route, state, &[permission])
}

/// 需要同时具备多个权限时使用；所有权限都在 auth 内层。
fn guarded_many(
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
        (state.clone(), Role::Merchant),
        auth_middleware,
    ))
}
