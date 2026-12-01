use axum::{
    Json,
    http::{HeaderMap, HeaderName, HeaderValue, StatusCode},
    response::{IntoResponse, Response},
};
use common::response::{ApiResponse, Meta};
use serde::Serialize;

use crate::grpc::BusinessStatus;

/// 成功响应的 HTTP 包装。
///
/// `common::ApiResponse` 只描述「信封长什么样」；把它变成 HTTP 响应是 gateway 的事。
/// 不能把 `IntoResponse` 写在 common —— 那会让 identity / catalog / order 都被迫依赖 axum
/// （§2：只有 gateway 说 HTTP）。这里用 newtype 绕过孤儿规则。
///
/// 响应头也由它携带，所以所有 handler 的签名都是 `Result<Envelope<T>, ApiError>`：
/// 挂 Cookie / trace_id 只是函数体里多一句 `.header(...)`，不会改变签名。
pub struct Envelope<T> {
    body: ApiResponse<T>,
    status: StatusCode,
    headers: HeaderMap,
}

impl<T: Serialize> Envelope<T> {
    pub fn ok(data: T) -> Self {
        Self::with_status(StatusCode::OK, data)
    }

    /// 注册成功用 201（§7），而不是 200。
    pub fn created(data: T) -> Self {
        Self::with_status(StatusCode::CREATED, data)
    }

    /// 成功 + 分页信息：`data` 只放资源，分页只进 `meta`（§5）。
    pub fn ok_with_meta(data: T, meta: Meta) -> Self {
        let mut envelope = Self::with_status(StatusCode::OK, data);
        envelope.body.meta = meta;
        envelope
    }

    /// 业务失败：HTTP 200 + 响应体里的 code/message，`data` 恒为 null。
    ///
    /// 业务状态由 identity 的 `BusinessStatus` 原样带过来，gateway 不重新解释。
    pub fn business(status: BusinessStatus) -> Self {
        Self {
            body: ApiResponse {
                code: status.code,
                message: status.message,
                data: None,
                meta: Meta::default(),
                trace_id: String::new(),
            },
            status: StatusCode::OK,
            headers: HeaderMap::new(),
        }
    }

    fn with_status(status: StatusCode, data: T) -> Self {
        Self {
            body: ApiResponse::ok(data),
            status,
            headers: HeaderMap::new(),
        }
    }

    /// 追加一个响应头。
    ///
    /// 用 `append` 而不是 `insert`：`Set-Cookie` 允许出现多次，
    /// `insert` 会把前一条覆盖掉。
    pub fn header(mut self, name: HeaderName, value: HeaderValue) -> Self {
        self.headers.append(name, value);
        self
    }
}

impl<T: Serialize> IntoResponse for Envelope<T> {
    fn into_response(self) -> Response {
        let mut response = (self.status, Json(self.body)).into_response();

        // HeaderMap 的 IntoIter 会把同名多值编成 (Some(name), v1) / (None, v2)，
        // 对应的 Extend 实现是追加语义 —— 多个 Set-Cookie 不会互相覆盖。
        response.headers_mut().extend(self.headers);

        response
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::http::header::SET_COOKIE;

    #[tokio::test]
    async fn cookie_header_is_attached_to_response() {
        let cookie = HeaderValue::from_static("session=abc; HttpOnly; Path=/");

        let response = Envelope::ok(()).header(SET_COOKIE, cookie).into_response();

        assert_eq!(response.status(), StatusCode::OK);
        assert_eq!(
            response.headers().get(SET_COOKIE).unwrap(),
            "session=abc; HttpOnly; Path=/"
        );
    }

    #[tokio::test]
    async fn multiple_set_cookie_headers_are_kept() {
        let response = Envelope::ok(())
            .header(SET_COOKIE, HeaderValue::from_static("a=1"))
            .header(SET_COOKIE, HeaderValue::from_static("b=2"))
            .into_response();

        let values: Vec<_> = response
            .headers()
            .get_all(SET_COOKIE)
            .iter()
            .map(|value| value.to_str().unwrap())
            .collect();

        assert_eq!(values, ["a=1", "b=2"]);
    }

    #[tokio::test]
    async fn unit_data_serializes_to_null() {
        let response = Envelope::ok(()).into_response();
        let body = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap();
        let json: serde_json::Value = serde_json::from_slice(&body).unwrap();

        assert!(json["data"].is_null(), "body: {json}");
        assert_eq!(json["code"], 0, "body: {json}");
    }

    /// 分页信息进 meta，不混进 data。
    #[tokio::test]
    async fn ok_with_meta_serializes_pagination() {
        let meta = Meta {
            total: Some(42),
            page: Some(2),
            page_size: Some(10),
        };

        let response = Envelope::ok_with_meta(Vec::<String>::new(), meta).into_response();
        let body = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap();
        let json: serde_json::Value = serde_json::from_slice(&body).unwrap();

        assert_eq!(json["data"], serde_json::json!([]), "body: {json}");
        assert_eq!(json["meta"]["total"], 42, "body: {json}");
        assert_eq!(json["meta"]["page"], 2, "body: {json}");
        assert_eq!(json["meta"]["page_size"], 10, "body: {json}");
    }

    /// 业务失败必须是 HTTP 200 + 信封里的 code，不能变成 4xx。
    #[tokio::test]
    async fn business_status_uses_200_and_keeps_code() {
        let status = BusinessStatus {
            code: 1001,
            message: "用户名或密码错误".to_owned(),
        };

        let response = Envelope::<()>::business(status).into_response();
        assert_eq!(response.status(), StatusCode::OK);

        let body = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap();
        let json: serde_json::Value = serde_json::from_slice(&body).unwrap();

        assert_eq!(json["code"], 1001, "body: {json}");
        assert_eq!(json["message"], "用户名或密码错误", "body: {json}");
        assert!(json["data"].is_null(), "body: {json}");
    }
}
