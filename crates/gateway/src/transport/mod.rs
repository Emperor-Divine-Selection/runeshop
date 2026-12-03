//! 入站 HTTP 传输层：Cookie、客户端 IP、错误映射、响应信封。
//!
//! 出站 gRPC（生成的契约 + client）在 `crate::grpc`。
pub mod client_ip;
pub mod cookie;
pub mod error;
pub mod extract;
pub mod response;
