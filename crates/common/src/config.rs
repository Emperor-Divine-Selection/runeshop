use std::{env, fmt, str::FromStr};

/// 启动配置错误。
///
/// 只给启动服务的人看：必须能直接指出「哪个环境变量、值是什么、应该是什么」。
pub struct ConfigError {
    message: String,
}

impl ConfigError {
    fn new(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
        }
    }
}

impl fmt::Display for ConfigError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

impl fmt::Debug for ConfigError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for ConfigError {}

/// 读取必填环境变量。
pub fn required(name: &str) -> Result<String, ConfigError> {
    env::var(name).map_err(|_| ConfigError::new(format!("缺少环境变量 {name}")))
}

/// 读取并解析必填环境变量；`expected` 是给人看的类型说明。
pub fn parse_required<T>(name: &str, expected: &str) -> Result<T, ConfigError>
where
    T: FromStr,
{
    let raw = required(name)?;
    raw.parse::<T>()
        .map_err(|_| ConfigError::new(format!("环境变量 {name} 的值是 {raw:?}，应该是{expected}")))
}
