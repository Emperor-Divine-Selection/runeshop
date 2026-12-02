/// 客户端 IP 的 gRPC metadata key。
///
/// 跨服务契约：gateway 写、identity 读。放在 `common` 是因为两边各写一份字符串时，
/// 拼错不会有任何编译错误 —— 只会静默地「没有 IP」，IP 限制从不生效。
pub const CLIENT_IP: &str = "x-client-ip";

/// 登录审计用的 User-Agent；gateway 写，identity 读。
pub const USER_AGENT: &str = "x-user-agent";
