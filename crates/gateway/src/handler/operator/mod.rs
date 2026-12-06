mod account;
mod application;
mod attribute;
mod audit;
mod auth;
mod avatar;
mod brand;
mod catalog_audit;
mod category;
mod merchant;
mod password;
mod product;
mod profile;
mod role;
mod shop;
mod spec;

pub use account::*;
pub use application::*;
pub use attribute::*;
pub use audit::*;
pub use auth::*;
pub use avatar::*;
pub use brand::*;
pub use catalog_audit::*;
pub use category::*;
pub use merchant::*;
pub use password::*;
pub use product::*;
pub use profile::*;
pub use role::*;
pub use shop::*;
pub use spec::*;

use std::net::IpAddr;

use axum::http::{HeaderMap, header::USER_AGENT};
use common::code::ApiCode;

use crate::grpc::{BusinessStatus, attach_actor_id, attach_client_ip, attach_user_agent};
use crate::middleware::CurrentUser;

pub(crate) const DEFAULT_PAGE_SIZE: u32 = 20;

pub(crate) fn invalid_params(message: String) -> BusinessStatus {
    BusinessStatus {
        code: ApiCode::InvalidParams as i32,
        message,
    }
}

/// 给发往内部服务的写请求补审计上下文：actor / IP / UA。
pub(crate) fn attach_audit_metadata<T>(
    request: &mut tonic::Request<T>,
    current: &CurrentUser,
    ip: Option<IpAddr>,
    headers: &HeaderMap,
) {
    let user_agent = headers
        .get(USER_AGENT)
        .and_then(|value| value.to_str().ok());

    attach_actor_id(request, &current.id);
    attach_client_ip(request, ip);
    attach_user_agent(request, user_agent);
}
