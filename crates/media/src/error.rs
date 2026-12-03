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
    }
}
