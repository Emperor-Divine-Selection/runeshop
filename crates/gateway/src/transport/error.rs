use std::fmt::Display;

use axum::Json;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use common::code::ApiCode;
use common::response::{ApiResponse, Meta};
use tonic::Status;

/// 传输层错误。
///
/// **只表示「这次调用在网络 / 协议 / 服务可用性上出了问题」**，不携带业务语义。
/// 业务失败走 `Envelope::business(...)`（HTTP 200 + 信封里的 code）。
#[derive(Debug)]
pub struct ApiError {
    pub status: StatusCode,
    pub message: String,
}

impl ApiError {
    /// 请求体太大（头像最多 5MB）。
    pub fn payload_too_large(message: impl Into<String>) -> Self {
        Self {
            status: StatusCode::PAYLOAD_TOO_LARGE,
            message: message.into(),
        }
    }

    /// 请求内容本身坏了（JSON 解析失败、查询参数类型不对）。
    ///
    /// 具体原因由提取器写日志；响应里只给固定人话。
    pub fn bad_request(message: impl Into<String>) -> Self {
        Self {
            status: StatusCode::BAD_REQUEST,
            message: message.into(),
        }
    }

    /// 我们自己发现了「不该发生」的情况（比如 identity 响应缺字段）。
    ///
    /// 具体原因只写日志；响应里统一是「服务暂时不可用」，
    /// 不把内部结构（identity、status、字段名）暴露给用户。
    pub fn internal(message: impl Into<String>) -> Self {
        let detail = message.into();
        tracing::error!(detail = %detail, "网关内部错误");

        Self {
            status: StatusCode::INTERNAL_SERVER_ERROR,
            message: "服务暂时不可用".to_owned(),
        }
    }
}

impl Display for ApiError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "[{}] {}", self.status.as_u16(), self.message)
    }
}

impl std::error::Error for ApiError {}

/// gRPC 传输状态 → HTTP 状态码 + 固定人话。
///
/// 业务失败不会走这里：它们由 identity 放进 `BusinessStatus`，以 `Ok` 响应返回。
/// 所以这里的 `Status` 只表示传输 / 程序错误，原始 message 只进日志，不返回给用户。
impl From<Status> for ApiError {
    fn from(value: Status) -> Self {
        let status = match value.code() {
            tonic::Code::InvalidArgument => StatusCode::BAD_REQUEST,
            tonic::Code::Unauthenticated => StatusCode::UNAUTHORIZED,
            tonic::Code::PermissionDenied => StatusCode::FORBIDDEN,
            tonic::Code::NotFound => StatusCode::NOT_FOUND,
            tonic::Code::AlreadyExists => StatusCode::CONFLICT,
            tonic::Code::ResourceExhausted => StatusCode::TOO_MANY_REQUESTS,
            tonic::Code::Unavailable => StatusCode::SERVICE_UNAVAILABLE,
            tonic::Code::DeadlineExceeded => StatusCode::GATEWAY_TIMEOUT,
            _ => StatusCode::INTERNAL_SERVER_ERROR,
        };

        let message = match value.code() {
            tonic::Code::InvalidArgument => "请求内容不正确",
            tonic::Code::Unauthenticated => "请先登录",
            tonic::Code::PermissionDenied => "没有这个操作的权限",
            tonic::Code::NotFound => "要找的内容不存在",
            tonic::Code::AlreadyExists => "内容已存在",
            tonic::Code::ResourceExhausted => "操作太频繁，请稍后再试",
            tonic::Code::Unavailable => "服务暂时不可用",
            tonic::Code::DeadlineExceeded => "服务响应超时，请稍后再试",
            _ => "服务暂时不可用",
        };

        if status.is_server_error() {
            tracing::error!(
                grpc_code = ?value.code(),
                grpc_message = value.message(),
                "内部服务调用失败"
            );
        } else {
            tracing::warn!(
                grpc_code = ?value.code(),
                grpc_message = value.message(),
                "内部服务调用被拒绝"
            );
        }

        Self {
            status,
            message: message.to_owned(),
        }
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        let body = ApiResponse::<()> {
            // 传输层失败没有业务码，统一用 5000；HTTP status 负责区分 400 / 503 / 504
            code: ApiCode::Internal as i32,
            message: self.message,
            data: None,
            meta: Meta::default(),
            trace_id: String::new(),
        };

        (self.status, Json(body)).into_response()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 5xx：HTTP 用真实原因（503），body 不泄漏原始 message。
    #[tokio::test]
    async fn unavailable_maps_to_503_and_hides_message() {
        let err: ApiError = Status::unavailable("connection refused").into();

        assert_eq!(err.status, StatusCode::SERVICE_UNAVAILABLE);
        assert_eq!(err.message, "服务暂时不可用");

        let resp = err.into_response();
        assert_eq!(resp.status(), StatusCode::SERVICE_UNAVAILABLE);

        let body = axum::body::to_bytes(resp.into_body(), usize::MAX)
            .await
            .expect("读取 body 失败");
        let json: serde_json::Value = serde_json::from_slice(&body).expect("解析 JSON 失败");

        assert_eq!(json["code"], 5000, "body: {json}");
        assert_eq!(json["message"], "服务暂时不可用", "body: {json}");
        assert!(json["data"].is_null(), "body: {json}");
        assert!(json["meta"].is_object(), "body: {json}");
    }

    /// 4xx：调用方问题，但只给固定人话；原始 message 只进日志。
    #[tokio::test]
    async fn invalid_argument_maps_to_400_with_plain_message() {
        let err: ApiError = Status::invalid_argument("user_id 不是合法 UUID").into();

        assert_eq!(err.status, StatusCode::BAD_REQUEST);
        assert_eq!(err.message, "请求内容不正确");
    }

    /// 我们自己的内部错误：用户只看到通用文案，细节不泄漏。
    #[test]
    fn internal_error_hides_detail() {
        let err = ApiError::internal("identity 响应缺少 status");

        assert_eq!(err.status, StatusCode::INTERNAL_SERVER_ERROR);
        assert_eq!(err.message, "服务暂时不可用");
    }

    /// 超时不能报 500，要让前端 / 监控看到 504。
    #[tokio::test]
    async fn deadline_exceeded_maps_to_504() {
        let err: ApiError = Status::deadline_exceeded("timeout").into();
        assert_eq!(err.status, StatusCode::GATEWAY_TIMEOUT);
    }
}
