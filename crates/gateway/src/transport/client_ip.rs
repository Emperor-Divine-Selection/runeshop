use std::convert::Infallible;
use std::net::{IpAddr, SocketAddr};

use axum::extract::{ConnectInfo, FromRequestParts};
use axum::http::request::Parts;

/// 客户端 IP；拿不到就是 `None`，调用方按 fail-open 处理。
///
/// 信任规则：
/// - TCP 对端**不是回环** → 用对端地址，忽略 `X-Forwarded-For`
///   （公网直连时 header 可以随便伪造）
/// - TCP 对端**是回环** → 说明前面是本机反代（dev 的 Caddy），
///   读 `X-Forwarded-For` 的**最后一项**（最近的代理追加的那段）
/// - 没有 `ConnectInfo`（serve 没配 connect info）→ `None`，不做 IP 限制
pub struct ClientIp(pub Option<IpAddr>);

impl<S: Send + Sync> FromRequestParts<S> for ClientIp {
    type Rejection = Infallible;

    async fn from_request_parts(parts: &mut Parts, _state: &S) -> Result<Self, Self::Rejection> {
        let peer = match parts.extensions.get::<ConnectInfo<SocketAddr>>() {
            Some(info) => info.0,
            None => return Ok(Self(None)),
        };

        let peer_ip = peer.ip().to_canonical();

        if peer_ip.is_loopback() {
            return Ok(Self(forwarded_ip(parts).or(Some(peer_ip))));
        }

        Ok(Self(Some(peer_ip)))
    }
}

/// `X-Forwarded-For: client, proxy1, proxy2` —— 取最后一项。
fn forwarded_ip(parts: &Parts) -> Option<IpAddr> {
    let value = parts.headers.get("x-forwarded-for")?.to_str().ok()?;
    let last = value.rsplit(',').next()?.trim();
    last.parse::<IpAddr>().map(|ip| ip.to_canonical()).ok()
}
