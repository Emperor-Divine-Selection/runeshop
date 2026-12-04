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

use crate::grpc::catalog::catalog_service_client::CatalogServiceClient;
use crate::grpc::identity_service_client::IdentityServiceClient;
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

    // 没有超时的话：identity 活着但卡住（例如数据库连接不上），gateway 会无限期等待，
    // 前端只能一直转圈，比直接 500 更难排查
    let channel = Channel::from_shared(identity_url)?
        .timeout(Duration::from_secs(3))
        .connect()
        .await?;

    let identity = IdentityServiceClient::new(channel);

    let catalog_channel = Channel::from_shared(catalog_url)?
        .timeout(Duration::from_secs(3))
        .connect()
        .await?;

    let catalog = CatalogServiceClient::new(catalog_channel);

    let state = GatewayState {
        identity,
        catalog,
        session_ttl_seconds,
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
