mod account;
mod application;
mod attribute;
mod audit;
mod auth;
mod avatar;
mod brand;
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
pub use category::*;
pub use merchant::*;
pub use password::*;
pub use product::*;
pub use profile::*;
pub use role::*;
pub use shop::*;
pub use spec::*;

use common::code::ApiCode;

use crate::grpc::BusinessStatus;

pub(crate) const DEFAULT_PAGE_SIZE: u32 = 20;

pub(crate) fn invalid_params(message: String) -> BusinessStatus {
    BusinessStatus {
        code: ApiCode::InvalidParams as i32,
        message,
    }
}
