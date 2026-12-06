use axum::{
    Router,
    extract::DefaultBodyLimit,
    middleware,
    routing::{MethodRouter, get, patch, post, put},
};
use common::{permission, role::Role};

use crate::handler::merchant;
use crate::middleware::auth::auth_middleware;
use crate::middleware::permission::require_permission;
use crate::state::GatewayState;
use crate::transport::extract::MAX_IMAGE_BYTES;

const PRODUCT_MANAGE: &str = "product.manage";
const SHOP_PROFILE: &str = "shop.profile";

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
            .merge(guarded(
                post(merchant::create_product),
                &state,
                permission::merchant::PRODUCT_CREATE,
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
            patch(merchant::replace_product_attributes)
                .route_layer(middleware::from_fn_with_state(
                    (state.clone(), PRODUCT_MANAGE),
                    require_permission,
                ))
                .route_layer(middleware::from_fn_with_state(
                    (state.clone(), Role::Merchant),
                    auth_middleware,
                )),
        )
        .route(
            "/merchant/products/{id}/images",
            put(merchant::replace_product_images)
                .route_layer(middleware::from_fn_with_state(
                    (state.clone(), PRODUCT_MANAGE),
                    require_permission,
                ))
                .route_layer(middleware::from_fn_with_state(
                    (state.clone(), Role::Merchant),
                    auth_middleware,
                )),
        )
        .route(
            "/merchant/products/{id}/skus",
            post(merchant::add_product_sku)
                .route_layer(middleware::from_fn_with_state(
                    (state.clone(), PRODUCT_MANAGE),
                    require_permission,
                ))
                .route_layer(middleware::from_fn_with_state(
                    (state.clone(), Role::Merchant),
                    auth_middleware,
                )),
        )
        .route(
            "/merchant/skus/{id}",
            patch(merchant::update_product_sku)
                .delete(merchant::delete_product_sku)
                .route_layer(middleware::from_fn_with_state(
                    (state.clone(), PRODUCT_MANAGE),
                    require_permission,
                ))
                .route_layer(middleware::from_fn_with_state(
                    (state.clone(), Role::Merchant),
                    auth_middleware,
                )),
        )
        .route(
            "/merchant/products/{id}/archive",
            post(merchant::archive_product)
                .route_layer(middleware::from_fn_with_state(
                    (state.clone(), PRODUCT_MANAGE),
                    require_permission,
                ))
                .route_layer(middleware::from_fn_with_state(
                    (state.clone(), Role::Merchant),
                    auth_middleware,
                )),
        )
        .route(
            "/merchant/products/{id}/restore",
            post(merchant::restore_product)
                .route_layer(middleware::from_fn_with_state(
                    (state.clone(), PRODUCT_MANAGE),
                    require_permission,
                ))
                .route_layer(middleware::from_fn_with_state(
                    (state.clone(), Role::Merchant),
                    auth_middleware,
                )),
        )
        .route(
            "/merchant/products/{id}/publish",
            post(merchant::publish_product)
                .route_layer(middleware::from_fn_with_state(
                    (state.clone(), PRODUCT_MANAGE),
                    require_permission,
                ))
                .route_layer(middleware::from_fn_with_state(
                    (state.clone(), Role::Merchant),
                    auth_middleware,
                )),
        )
        .route(
            "/merchant/products/{id}/off-shelf",
            post(merchant::off_shelf_product)
                .route_layer(middleware::from_fn_with_state(
                    (state.clone(), PRODUCT_MANAGE),
                    require_permission,
                ))
                .route_layer(middleware::from_fn_with_state(
                    (state.clone(), Role::Merchant),
                    auth_middleware,
                )),
        )
        .route(
            "/merchant/products/images",
            post(merchant::upload_product_image)
                .layer(DefaultBodyLimit::max(MAX_IMAGE_BYTES))
                .route_layer(middleware::from_fn_with_state(
                    (state.clone(), PRODUCT_MANAGE),
                    require_permission,
                ))
                .route_layer(middleware::from_fn_with_state(
                    (state.clone(), Role::Merchant),
                    auth_middleware,
                )),
        )
        .route(
            "/merchant/categories",
            get(merchant::list_categories)
                .route_layer(middleware::from_fn_with_state(
                    (state.clone(), PRODUCT_MANAGE),
                    require_permission,
                ))
                .route_layer(middleware::from_fn_with_state(
                    (state.clone(), Role::Merchant),
                    auth_middleware,
                )),
        )
        .route(
            "/merchant/categories/{id}/attributes",
            get(merchant::list_attributes)
                .route_layer(middleware::from_fn_with_state(
                    (state.clone(), PRODUCT_MANAGE),
                    require_permission,
                ))
                .route_layer(middleware::from_fn_with_state(
                    (state.clone(), Role::Merchant),
                    auth_middleware,
                )),
        )
        .route(
            "/merchant/brands",
            get(merchant::list_brands)
                .route_layer(middleware::from_fn_with_state(
                    (state.clone(), PRODUCT_MANAGE),
                    require_permission,
                ))
                .route_layer(middleware::from_fn_with_state(
                    (state.clone(), Role::Merchant),
                    auth_middleware,
                )),
        )
        .route(
            "/merchant/spec-groups",
            get(merchant::list_spec_groups)
                .route_layer(middleware::from_fn_with_state(
                    (state.clone(), PRODUCT_MANAGE),
                    require_permission,
                ))
                .route_layer(middleware::from_fn_with_state(
                    (state.clone(), Role::Merchant),
                    auth_middleware,
                )),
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
            get(merchant::get_shop)
                .patch(merchant::update_shop)
                .route_layer(middleware::from_fn_with_state(
                    (state.clone(), SHOP_PROFILE),
                    require_permission,
                ))
                .route_layer(middleware::from_fn_with_state(
                    (state.clone(), Role::Merchant),
                    auth_middleware,
                )),
        )
        .route(
            "/merchant/shop/logo",
            post(merchant::upload_logo)
                .layer(DefaultBodyLimit::max(MAX_IMAGE_BYTES))
                .route_layer(middleware::from_fn_with_state(
                    (state.clone(), SHOP_PROFILE),
                    require_permission,
                ))
                .route_layer(middleware::from_fn_with_state(
                    (state.clone(), Role::Merchant),
                    auth_middleware,
                )),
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
    route
        .route_layer(middleware::from_fn_with_state(
            (state.clone(), permission),
            require_permission,
        ))
        .route_layer(middleware::from_fn_with_state(
            (state.clone(), Role::Merchant),
            auth_middleware,
        ))
}
