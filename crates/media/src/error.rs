use thiserror::Error;

/// 媒体库的错误。
///
/// 调用方按变体决定业务码：`TooLarge` / `InvalidImage` → 1003，
/// `Storage` → 5000；`Config` 只应出现在启动阶段。
#[derive(Debug, Error)]
pub enum MediaError {
    #[error("[Config] 媒体配置有问题：{0}")]
    Config(String),
    #[error("[TooLarge] 图片不能超过 {}", format_mb(.limit))]
    TooLarge { limit: usize },
    #[error("[InvalidImage] {0}")]
    InvalidImage(String),
    #[error("[Storage] 图片仓库操作失败：{0}")]
    Storage(String),
}

impl MediaError {
    /// 给用户看的文案；技术细节留在 `Display` 里进日志。
    pub fn user_message(&self) -> String {
        match self {
            Self::TooLarge { limit } => format!("图片不能超过 {}", format_mb(limit)),
            Self::InvalidImage(_) => "图片格式不支持，或者图片内容已经损坏".to_owned(),
            Self::Config(_) | Self::Storage(_) => "图片保存失败，请稍后再试".to_owned(),
        }
    }
}

fn format_mb(limit: &usize) -> String {
    let megabytes = *limit as f64 / (1024.0 * 1024.0);
    format!("{megabytes:.1} MB")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn too_large_message_is_human_readable() {
        let error = MediaError::TooLarge {
            limit: 5 * 1024 * 1024,
        };
        assert_eq!(error.to_string(), "[TooLarge] 图片不能超过 5.0 MB");
        assert_eq!(error.user_message(), "图片不能超过 5.0 MB");
    }

    #[test]
    fn storage_error_hides_detail_from_user() {
        let error = MediaError::Storage("connection refused".to_owned());
        assert_eq!(error.user_message(), "图片保存失败，请稍后再试");
    }

    #[test]
    fn invalid_image_hides_english_detail() {
        let error = MediaError::InvalidImage("The image format could not be determined".to_owned());
        assert_eq!(error.user_message(), "图片格式不支持，或者图片内容已经损坏");
    }
}
