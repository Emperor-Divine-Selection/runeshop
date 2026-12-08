use axum::extract::Request;
use axum::http::header::{CACHE_CONTROL, COOKIE, HOST, HeaderMap, HeaderValue, ORIGIN, REFERER};
use axum::http::{Method, StatusCode};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};
use common::code::ApiCode;

use crate::grpc::BusinessStatus;
use crate::transport::response::Envelope;

/// CSRF 兜底：SameSite=Lax 是主防线，这里补同源来源校验。
///
/// 规则：
/// - 安全方法（GET / HEAD / OPTIONS）直接放行
/// - `Sec-Fetch-Site: cross-site` 一律拒绝
/// - 带 `Origin` / `Referer` 时必须和 `Host`（优先 `X-Forwarded-Host`）一致
/// - 两者都没有时：只有不带 session Cookie 的请求才放行（curl / 公开 JSON 接口）
pub async fn csrf_fallback(request: Request, next: Next) -> Response {
    if !is_unsafe_method(request.method()) {
        return next.run(request).await;
    }

    if is_same_source(request.headers()) {
        return next.run(request).await;
    }

    let mut response = Envelope::<()>::business(BusinessStatus {
        code: ApiCode::Internal as i32,
        message: "请求来源不合法".to_owned(),
    })
    .into_response();
    *response.status_mut() = StatusCode::FORBIDDEN;
    response
}

/// 统一补安全响应头；认证相关响应不缓存。
pub async fn security_headers(request: Request, next: Next) -> Response {
    let path = request.uri().path().to_owned();
    let mut response = next.run(request).await;
    let headers = response.headers_mut();

    headers.insert(
        "x-content-type-options",
        HeaderValue::from_static("nosniff"),
    );
    headers.insert("referrer-policy", HeaderValue::from_static("no-referrer"));

    if path.starts_with("/customer/auth")
        || path.starts_with("/merchant/auth")
        || path.starts_with("/operator/auth")
    {
        headers.insert(CACHE_CONTROL, HeaderValue::from_static("no-store"));
    }

    if headers.contains_key(axum::http::header::SET_COOKIE) {
        headers.insert(CACHE_CONTROL, HeaderValue::from_static("no-store"));
    }

    response
}

fn is_unsafe_method(method: &Method) -> bool {
    !matches!(*method, Method::GET | Method::HEAD | Method::OPTIONS)
}

fn is_same_source(headers: &HeaderMap) -> bool {
    if headers
        .get("sec-fetch-site")
        .and_then(|value| value.to_str().ok())
        .is_some_and(|value| value.eq_ignore_ascii_case("cross-site"))
    {
        return false;
    }

    let Some(source) = headers
        .get(ORIGIN)
        .or_else(|| headers.get(REFERER))
        .and_then(|value| value.to_str().ok())
    else {
        return !has_session_cookie(headers);
    };

    let Some(target_host) = headers
        .get("x-forwarded-host")
        .or_else(|| headers.get(HOST))
        .and_then(|value| value.to_str().ok())
    else {
        return false;
    };

    let Some((scheme, source_host)) = split_scheme_and_authority(source) else {
        return false;
    };
    if !source_host.eq_ignore_ascii_case(target_host) {
        return false;
    }

    if let Some(proto) = headers
        .get("x-forwarded-proto")
        .and_then(|value| value.to_str().ok())
    {
        if !scheme.eq_ignore_ascii_case(proto) {
            return false;
        }
    }

    true
}

fn split_scheme_and_authority(source: &str) -> Option<(&str, &str)> {
    let (scheme, rest) = source.split_once("://")?;
    let authority = rest.split('/').next()?.trim();
    if scheme.is_empty() || authority.is_empty() {
        return None;
    }
    Some((scheme, authority))
}

fn has_session_cookie(headers: &HeaderMap) -> bool {
    let Some(cookies) = headers.get(COOKIE).and_then(|value| value.to_str().ok()) else {
        return false;
    };

    cookies.split(';').any(|cookie| {
        let name = cookie.split('=').next().unwrap_or("").trim();
        matches!(
            name,
            "session_customer" | "session_merchant" | "session_operator"
        )
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn headers(pairs: &[(&str, &str)]) -> HeaderMap {
        let mut headers = HeaderMap::new();
        for (name, value) in pairs {
            headers.insert(
                name.parse::<axum::http::HeaderName>().expect("header name"),
                HeaderValue::from_str(value).expect("header value"),
            );
        }
        headers
    }

    #[test]
    fn cross_site_is_rejected() {
        let headers = headers(&[("sec-fetch-site", "cross-site")]);
        assert!(!is_same_source(&headers));
    }

    #[test]
    fn same_host_origin_is_allowed() {
        let headers = headers(&[
            ("host", "localhost:5173"),
            ("origin", "http://localhost:5173"),
        ]);
        assert!(is_same_source(&headers));
    }

    #[test]
    fn different_host_is_rejected() {
        let headers = headers(&[
            ("host", "localhost:5173"),
            ("origin", "http://evil.example"),
        ]);
        assert!(!is_same_source(&headers));
    }

    #[test]
    fn missing_source_requires_no_session_cookie() {
        let anonymous = headers(&[]);
        assert!(is_same_source(&anonymous));

        let with_cookie = headers(&[("cookie", "session_operator=abc")]);
        assert!(!is_same_source(&with_cookie));
    }
}
