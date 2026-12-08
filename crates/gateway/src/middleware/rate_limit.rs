use std::collections::HashMap;
use std::net::IpAddr;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use axum::extract::{FromRequestParts, Request, State};
use axum::http::StatusCode;
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};
use common::code::ApiCode;

use crate::grpc::BusinessStatus;
use crate::state::GatewayState;
use crate::transport::client_ip::ClientIp;
use crate::transport::response::Envelope;

/// 普通接口：每个 IP 每分钟最多 120 次。
pub const GLOBAL_LIMIT_PER_MINUTE: u32 = 120;
/// 登录 / 注册 / 入驻申请等敏感接口：每个 IP 每分钟最多 20 次。
pub const SENSITIVE_LIMIT_PER_MINUTE: u32 = 20;
/// 图片上传入口：每个 IP 每分钟最多 10 次。
pub const UPLOAD_LIMIT_PER_MINUTE: u32 = 10;

const WINDOW: Duration = Duration::from_secs(60);
const MAX_TRACKED_IPS: usize = 4096;

#[derive(Debug)]
struct Window {
    started_at: Instant,
    count: u32,
}

/// 进程内固定窗口限流器。
///
/// 单实例部署够用；多副本时每个副本各算各的，总量会乘以副本数。
/// 这里刻意不引入 Valkey：限流是防滥用，不是授权，丢一点计数不影响正确性。
#[derive(Debug)]
pub struct RateLimiter {
    limit: u32,
    window: Duration,
    entries: Mutex<HashMap<IpAddr, Window>>,
}

impl RateLimiter {
    pub fn new(limit: u32) -> Self {
        Self {
            limit,
            window: WINDOW,
            entries: Mutex::new(HashMap::new()),
        }
    }

    /// 返回 `true` = 放行；`false` = 超过窗口上限。
    pub fn check(&self, ip: IpAddr) -> bool {
        let now = Instant::now();
        let mut entries = self
            .entries
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());

        if entries.len() > MAX_TRACKED_IPS {
            entries
                .retain(|_, entry| now.saturating_duration_since(entry.started_at) < self.window);
        }

        let entry = entries.entry(ip).or_insert(Window {
            started_at: now,
            count: 0,
        });

        if now.saturating_duration_since(entry.started_at) >= self.window {
            *entry = Window {
                started_at: now,
                count: 0,
            };
        }

        entry.count += 1;
        entry.count <= self.limit
    }
}

#[derive(Clone, Copy, Debug)]
pub enum RateLimitPolicy {
    Global,
    Sensitive,
    Upload,
}

#[derive(Clone, Debug)]
pub struct RateLimiters {
    pub global: Arc<RateLimiter>,
    pub sensitive: Arc<RateLimiter>,
    pub upload: Arc<RateLimiter>,
}

impl RateLimiters {
    pub fn new() -> Self {
        Self {
            global: Arc::new(RateLimiter::new(GLOBAL_LIMIT_PER_MINUTE)),
            sensitive: Arc::new(RateLimiter::new(SENSITIVE_LIMIT_PER_MINUTE)),
            upload: Arc::new(RateLimiter::new(UPLOAD_LIMIT_PER_MINUTE)),
        }
    }

    pub fn limiter(&self, policy: RateLimitPolicy) -> &RateLimiter {
        match policy {
            RateLimitPolicy::Global => &self.global,
            RateLimitPolicy::Sensitive => &self.sensitive,
            RateLimitPolicy::Upload => &self.upload,
        }
    }
}

impl Default for RateLimiters {
    fn default() -> Self {
        Self::new()
    }
}

/// 按路径选择限流桶：上传最严，登录 / 注册 / 申请次之，其余走全局。
fn policy_for_path(path: &str) -> RateLimitPolicy {
    if matches!(
        path,
        "/customer/auth/avatar"
            | "/merchant/auth/avatar"
            | "/operator/auth/avatar"
            | "/merchant/products/images"
            | "/merchant/shop/logo"
            | "/operator/brands/logo"
    ) {
        return RateLimitPolicy::Upload;
    }

    if matches!(
        path,
        "/customer/auth/register"
            | "/customer/auth/login"
            | "/customer/auth/password"
            | "/merchant/auth/login"
            | "/merchant/auth/setup-password"
            | "/merchant/auth/password"
            | "/merchant/applications"
            | "/operator/auth/login"
            | "/operator/auth/password"
    ) {
        return RateLimitPolicy::Sensitive;
    }

    RateLimitPolicy::Global
}

/// 全局限流中间件：按客户端 IP 分桶，超限返回 429 + `1007`。
///
/// 拿不到 IP 时直接放行（和 `ClientIp` 的 fail-open 规则一致）：
/// 限流是防滥用，不是授权，不能因为拿不到 IP 把正常请求全拒了。
pub async fn rate_limit(
    State(state): State<GatewayState>,
    request: Request,
    next: Next,
) -> Response {
    let policy = policy_for_path(request.uri().path());
    let (mut parts, body) = request.into_parts();
    let ClientIp(ip) = ClientIp::from_request_parts(&mut parts, &state)
        .await
        .unwrap_or(ClientIp(None));
    let request = Request::from_parts(parts, body);

    let Some(ip) = ip else {
        return next.run(request).await;
    };

    if state.rate_limiters.limiter(policy).check(ip) {
        return next.run(request).await;
    }

    tracing::warn!(%ip, ?policy, "请求触发限流");
    let mut response = Envelope::<()>::business(BusinessStatus {
        code: ApiCode::TooManyAttempts as i32,
        message: "请求过于频繁，请稍后再试".to_owned(),
    })
    .into_response();
    *response.status_mut() = StatusCode::TOO_MANY_REQUESTS;
    response
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ip() -> IpAddr {
        "203.0.113.9".parse().expect("测试 IP 应该合法")
    }

    #[test]
    fn allows_up_to_limit_then_rejects() {
        let limiter = RateLimiter::new(2);
        assert!(limiter.check(ip()));
        assert!(limiter.check(ip()));
        assert!(!limiter.check(ip()));
    }

    #[test]
    fn different_ips_have_separate_buckets() {
        let limiter = RateLimiter::new(1);
        let other: IpAddr = "203.0.113.10".parse().expect("测试 IP 应该合法");
        assert!(limiter.check(ip()));
        assert!(!limiter.check(ip()));
        assert!(limiter.check(other));
    }
}
