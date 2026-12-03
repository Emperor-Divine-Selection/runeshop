use std::env;

use crate::MediaError;

/// 未配置 `MEDIA_MAX_UPLOAD_BYTES` 时的上传上限（5 MB）。
const DEFAULT_MAX_UPLOAD_BYTES: usize = 5 * 1024 * 1024;

/// Garage（S3）连接配置。由各服务在启动时从环境变量读取。
pub struct MediaConfig {
    pub(crate) endpoint: String,
    pub(crate) region: String,
    pub(crate) bucket: String,
    pub(crate) access_key: String,
    pub(crate) secret_key: String,
    pub(crate) public_base_url: String,
    pub(crate) max_upload_bytes: usize,
}

impl MediaConfig {
    pub fn from_env() -> Result<Self, MediaError> {
        Ok(Self {
            endpoint: require_env("GARAGE_S3_ENDPOINT")?,
            region: require_env("GARAGE_S3_REGION")?,
            bucket: require_env("GARAGE_S3_BUCKET")?,
            access_key: require_env("GARAGE_S3_ACCESS_KEY")?,
            secret_key: require_env("GARAGE_S3_SECRET_KEY")?,
            public_base_url: require_env("MEDIA_PUBLIC_BASE_URL")?,
            max_upload_bytes: read_max_upload_bytes()?,
        })
    }
}

fn require_env(name: &str) -> Result<String, MediaError> {
    env::var(name).map_err(|_| MediaError::Config(format!("启动配置缺少环境变量 {name}")))
}

fn read_max_upload_bytes() -> Result<usize, MediaError> {
    match env::var("MEDIA_MAX_UPLOAD_BYTES") {
        Ok(raw) => raw.parse::<usize>().map_err(|_| {
            MediaError::Config(format!(
                "上传大小上限不是数字：MEDIA_MAX_UPLOAD_BYTES={raw}"
            ))
        }),
        Err(_) => Ok(DEFAULT_MAX_UPLOAD_BYTES),
    }
}
