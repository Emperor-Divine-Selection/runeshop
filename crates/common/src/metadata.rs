/// 客户端 IP 的 gRPC metadata key。
///
/// 跨服务契约：gateway 写、identity 读。放在 `common` 是因为两边各写一份字符串时，
/// 拼错不会有任何编译错误 —— 只会静默地「没有 IP」，IP 限制从不生效。
pub const CLIENT_IP: &str = "x-client-ip";

/// 登录审计用的 User-Agent；gateway 写，identity 读。
pub const USER_AGENT: &str = "x-user-agent";

/// 商品归属店铺；gateway 从 identity 查到后写，catalog 读。
pub const SHOP_ID: &str = "x-shop-id";

/// 当前操作者（商户账号 id）；gateway 写，catalog 读，用于审计。
pub const MERCHANT_ID: &str = "x-merchant-id";

/// 当前操作者（任意端账号 id）；gateway 写，identity 读，用于操作审计。
pub const ACTOR_ID: &str = "x-actor-id";

/// 内部服务共享令牌；gateway 写，identity / catalog 读，用于切断直连。
pub const SERVICE_TOKEN: &str = "x-service-token";
