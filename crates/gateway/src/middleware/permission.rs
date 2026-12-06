use axum::{
    extract::{Request, State},
    middleware::Next,
    response::{IntoResponse, Response},
};
use common::code::ApiCode;
use common::role::Role;

use crate::{
    grpc::{BusinessStatus, GetMerchantRequest, GetOperatorRequest},
    middleware::CurrentUser,
    state::GatewayState,
    transport::error::ApiError,
    transport::response::Envelope,
};

/// 权限中间件：要求当前用户拥有某个权限码（§11.5）。
///
/// **必须挂在 auth 中间件的内层**（也就是先写这条、后写 auth）——
/// axum 的 layer 是「后加的先跑」，auth 在外层先跑完，这里才拿得到 CurrentUser。
/// 拿不到时返回 500 而不是 403：那是装配错误，不该被当成「用户没权限」吞掉。
///
/// `"*"` 是 identity 给 owner / super_admin 的展开结果（§11.5），
/// gateway 只按数据判断，不在这里重新实现特判规则。
pub async fn require_permission(
    State((state, required)): State<(GatewayState, &'static str)>,
    request: Request,
    next: Next,
) -> Response {
    let Some(current) = request.extensions().get::<CurrentUser>().cloned() else {
        tracing::error!(
            permission = required,
            "权限检查拿不到当前用户（CurrentUser），请检查中间件顺序"
        );
        return ApiError::internal("权限检查拿不到当前用户（CurrentUser）").into_response();
    };

    let snapshot = match load_permissions(&state, &current).await {
        Ok(snapshot) => snapshot,
        Err(response) => return response,
    };

    if snapshot.must_change_password {
        return password_change_required();
    }

    if !allows(&snapshot.permissions, required) {
        return denied();
    }

    next.run(request).await
}

struct PermissionSnapshot {
    permissions: Vec<String>,
    must_change_password: bool,
}

/// 按端查权限：运营和商户各有自己的 `Get*` rpc，顾客没有权限体系。
async fn load_permissions(
    state: &GatewayState,
    current: &CurrentUser,
) -> Result<PermissionSnapshot, Response> {
    let mut client = state.identity.clone();

    match current.role {
        Role::Operator => {
            let reply = client
                .get_operator(GetOperatorRequest {
                    user_id: current.id.clone(), // 只能来自 token（§9.1）
                })
                .await
                .map_err(|status| ApiError::from(status).into_response())?
                .into_inner();

            let Some(status) = reply.status else {
                return Err(ApiError::internal(
                    "身份服务（identity）的 GetOperator 返回缺少状态字段（status）",
                )
                .into_response());
            };
            if status.code != 0 {
                return Err(Envelope::<()>::business(status).into_response());
            }

            Ok(PermissionSnapshot {
                permissions: reply.permissions,
                must_change_password: reply.must_change_password,
            })
        }
        Role::Merchant => {
            let reply = client
                .get_merchant(GetMerchantRequest {
                    user_id: current.id.clone(),
                })
                .await
                .map_err(|status| ApiError::from(status).into_response())?
                .into_inner();

            let status = reply.status.ok_or_else(|| {
                ApiError::internal("身份服务（identity）的 GetMerchant 返回缺少状态字段（status）")
                    .into_response()
            })?;
            if status.code != 0 {
                return Err(Envelope::<()>::business(status).into_response());
            }

            Ok(PermissionSnapshot {
                permissions: reply.permissions,
                must_change_password: reply.must_change_password,
            })
        }
        // 顾客端没有权限码；真走到这里说明路由挂错了
        Role::Customer => {
            tracing::warn!("顾客路由不应要求权限");
            Err(denied())
        }
    }
}

/// `"*"` 表示全部权限；否则必须精确匹配权限码。
fn allows(permissions: &[String], required: &str) -> bool {
    permissions
        .iter()
        .any(|permission| permission == "*" || permission == required)
}

/// 无权限：HTTP 200 + code 1005（§6）。
fn denied() -> Response {
    Envelope::<()>::business(BusinessStatus {
        code: ApiCode::NoPermission as i32,
        message: "没有这个操作的权限".to_owned(),
    })
    .into_response()
}

/// 初始密码未改：HTTP 200 + code 1008，前端跳到改密页。
fn password_change_required() -> Response {
    Envelope::<()>::business(BusinessStatus {
        code: ApiCode::PasswordChangeRequired as i32,
        message: "请先修改初始密码".to_owned(),
    })
    .into_response()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wildcard_allows_everything() {
        assert!(allows(&["*".to_owned()], "merchant_application.review"));
    }

    #[test]
    fn exact_code_is_required() {
        let permissions = vec![
            "merchant_application.list".to_owned(),
            "merchant_application.review".to_owned(),
        ];

        assert!(allows(&permissions, "merchant_application.review"));
        assert!(!allows(&permissions, "product.manage"));
        assert!(!allows(&[], "merchant_application.list"));
    }

    /// 前缀相同但码不同不能放行
    #[test]
    fn prefix_does_not_match() {
        let permissions = vec!["merchant_application.list".to_owned()];
        assert!(!allows(&permissions, "merchant_application.revie"));
    }
}
