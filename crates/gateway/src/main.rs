mod grpc;
mod handler;
mod middleware;
mod router;
mod state;
mod transport;

use std::error::Error;
use std::net::SocketAddr;
use std::time::Duration;

use common::{config, telemetry::log_init};
use tonic::transport::Channel;

use crate::grpc::auth::ServiceTokenInterceptor;
use crate::grpc::catalog::catalog_service_client::CatalogServiceClient;
use crate::grpc::identity_service_client::IdentityServiceClient;
use crate::middleware::rate_limit::RateLimiters;
use crate::state::GatewayState;

#[tokio::main]
async fn main() {
    if let Err(err) = run().await {
        eprintln!("启动失败：{err}");
        std::process::exit(1);
    }
}

async fn run() -> Result<(), Box<dyn Error>> {
    dotenvy::dotenv().ok();
    log_init("gateway");

    let session_ttl_seconds: u64 =
        config::parse_required("SESSION_TTL_SECONDS", "整数（单位：秒）")?;
    let identity_url = config::required("IDENTITY_GRPC_URL")?;
    let catalog_url = config::required("CATALOG_GRPC_URL")?;
    let internal_token = config::required("INTERNAL_SERVICE_TOKEN")?;

    let channel = connect_grpc("身份服务", &identity_url).await?;
    let identity = IdentityServiceClient::with_interceptor(
        channel,
        ServiceTokenInterceptor::new(internal_token.clone()),
    );

    let catalog_channel = connect_grpc("商品服务", &catalog_url).await?;
    let catalog = CatalogServiceClient::with_interceptor(
        catalog_channel,
        ServiceTokenInterceptor::new(internal_token),
    );

    let state = GatewayState {
        identity,
        catalog,
        session_ttl_seconds,
        rate_limiters: RateLimiters::new(),
    };

    let listener = tokio::net::TcpListener::bind("127.0.0.1:8080").await?;

    tracing::info!("网关已启动，监听 8080（gateway）");
    // 必须带 connect info，ClientIp 提取器才能拿到 TCP 对端地址
    axum::serve(
        listener,
        router::app(state).into_make_service_with_connect_info::<SocketAddr>(),
    )
    .await?;
    Ok(())
}

/// 连接内部 gRPC 服务。
///
/// 3 秒超时：服务活着但卡住（例如数据库连接不上）时，gateway 不能无限期等待，
/// 否则前端只能一直转圈，比直接 500 更难排查。
async fn connect_grpc(service: &str, url: &str) -> Result<Channel, Box<dyn Error>> {
    let endpoint = Channel::from_shared(url.to_owned())
        .map_err(|err| std::io::Error::other(format!("{service}地址不合法（{url}）：{err}")))?;

    let channel = endpoint
        .timeout(Duration::from_secs(3))
        .connect()
        .await
        .map_err(|err| std::io::Error::other(format!("连接{service}失败（{url}）：{err}")))?;

    Ok(channel)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn connect_error_names_service_and_url() {
        let error = match connect_grpc("测试服务", "http://127.0.0.1:1").await {
            Ok(_) => panic!("这个地址不应该连上"),
            Err(error) => error,
        };

        let message = error.to_string();
        assert!(message.contains("连接测试服务失败"));
        assert!(message.contains("http://127.0.0.1:1"));
    }
}
