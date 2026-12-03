//! 媒体对象存储：图片处理 + S3 上传 / 删除。
//!
//! 这不是服务，没有端口。identity / catalog 把本库链接进自己的进程调用。
//! 数据库只存本库返回的 key，浏览器通过 [`MediaStore::public_url`] 直接读 Garage。

mod config;
mod error;
mod image_processing;
mod store;

pub use config::MediaConfig;
pub use error::MediaError;
pub use store::{MediaKind, MediaStore};
