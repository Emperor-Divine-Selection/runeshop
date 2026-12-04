//! 统一的请求参数提取器。
//!
//! 直接用 axum 的 `Json` / `Query` 时，解析失败会返回 axum 自带的英文原文，
//! 不是我们的响应格式，用户也看不懂。这里包一层：
//! 原文只进日志，响应里给固定人话。

use axum::{
    body::Bytes,
    extract::{FromRequest, FromRequestParts, Json, Query, Request},
    http::{StatusCode, request::Parts},
};
use serde::de::DeserializeOwned;

use crate::transport::error::ApiError;

/// 图片上传的请求体上限（头像 / 商品封面，5 MB）。
pub const MAX_IMAGE_BYTES: usize = 5 * 1024 * 1024;

/// 原始请求体（头像上传用）。
pub struct ApiBytes(pub Bytes);

impl<S> FromRequest<S> for ApiBytes
where
    S: Send + Sync,
{
    type Rejection = ApiError;

    async fn from_request(req: Request, state: &S) -> Result<Self, Self::Rejection> {
        match Bytes::from_request(req, state).await {
            Ok(bytes) => Ok(Self(bytes)),
            Err(rejection) => {
                tracing::warn!(error = %rejection.body_text(), "读取请求体失败");

                if rejection.status() == StatusCode::PAYLOAD_TOO_LARGE {
                    Err(ApiError::payload_too_large("图片不能超过 5 MB"))
                } else {
                    Err(ApiError::bad_request("请求内容不正确"))
                }
            }
        }
    }
}

/// JSON 请求体。
#[derive(Debug)]
pub struct ApiJson<T>(pub T);

impl<T, S> FromRequest<S> for ApiJson<T>
where
    T: DeserializeOwned,
    S: Send + Sync,
{
    type Rejection = ApiError;

    async fn from_request(req: Request, state: &S) -> Result<Self, Self::Rejection> {
        match Json::<T>::from_request(req, state).await {
            Ok(Json(value)) => Ok(Self(value)),
            Err(rejection) => {
                tracing::warn!(error = %rejection.body_text(), "请求 JSON 解析失败");
                Err(ApiError::bad_request("请求内容格式不正确"))
            }
        }
    }
}

/// URL 查询参数。
#[derive(Debug)]
pub struct ApiQuery<T>(pub T);

impl<T, S> FromRequestParts<S> for ApiQuery<T>
where
    T: DeserializeOwned,
    S: Send + Sync,
{
    type Rejection = ApiError;

    async fn from_request_parts(parts: &mut Parts, state: &S) -> Result<Self, Self::Rejection> {
        match Query::<T>::from_request_parts(parts, state).await {
            Ok(Query(value)) => Ok(Self(value)),
            Err(rejection) => {
                tracing::warn!(error = %rejection.body_text(), "查询参数解析失败");
                Err(ApiError::bad_request("查询条件格式不正确"))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use axum::body::Body;
    use axum::http::{Request, StatusCode, header::CONTENT_TYPE};
    use serde::Deserialize;

    use super::*;

    #[derive(Debug, Deserialize)]
    struct TestBody {
        #[allow(dead_code)]
        username: String,
    }

    #[derive(Debug, Deserialize)]
    struct TestQuery {
        #[allow(dead_code)]
        page: u32,
    }

    #[tokio::test]
    async fn bad_json_returns_plain_message() {
        let request = Request::builder()
            .header(CONTENT_TYPE, "application/json")
            .body(Body::from("{not json"))
            .expect("构造请求");

        let error = ApiJson::<TestBody>::from_request(request, &())
            .await
            .expect_err("坏 JSON 应当被拒绝");

        assert_eq!(error.status, StatusCode::BAD_REQUEST);
        assert_eq!(error.message, "请求内容格式不正确");
    }

    #[tokio::test]
    async fn bad_query_returns_plain_message() {
        let request = Request::builder()
            .uri("/?page=abc")
            .body(Body::empty())
            .expect("构造请求");
        let (mut parts, _) = request.into_parts();

        let error = ApiQuery::<TestQuery>::from_request_parts(&mut parts, &())
            .await
            .expect_err("坏查询参数应当被拒绝");

        assert_eq!(error.status, StatusCode::BAD_REQUEST);
        assert_eq!(error.message, "查询条件格式不正确");
    }

    #[tokio::test]
    async fn api_bytes_reads_request_body() {
        let request = Request::builder()
            .body(Body::from("hello"))
            .expect("构造请求");

        let ApiBytes(bytes) = ApiBytes::from_request(request, &())
            .await
            .expect("读取请求体");

        assert_eq!(&bytes[..], b"hello");
    }
}
