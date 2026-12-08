mod grpc;
mod model;
mod service;
mod shop_projection;
mod state;
mod store;

use std::error::Error;
use std::net::SocketAddr;
use std::sync::Arc;

use common::{config, telemetry::log_init};
use media::{MediaConfig, MediaStore};
use sea_orm::Database;
use tonic::transport::Server;

use crate::grpc::catalog_service_server::CatalogServiceServer;
use crate::service::media_upload;
use crate::state::CatalogState;

#[tokio::main]
async fn main() {
    if let Err(err) = run().await {
        eprintln!("启动失败：{err}");
        std::process::exit(1);
    }
}

async fn run() -> Result<(), Box<dyn Error>> {
    dotenvy::dotenv().ok();
    log_init("catalog");

    let database_url = config::required("POSTGRES_URL_CATALOG")?;
    let valkey_url = config::required("VALKEY_URL")?;
    let grpc_addr: SocketAddr =
        config::parse_required("CATALOG_GRPC_ADDR", "地址（例如 127.0.0.1:50052）")?;

    let db = Database::connect(&database_url).await?;
    let media = Arc::new(MediaStore::new(MediaConfig::from_env()?)?);

    let projection_db = db.clone();
    tokio::spawn(async move {
        shop_projection::run(projection_db, valkey_url).await;
    });

    let media_gc_db = db.clone();
    let media_gc_store = media.clone();
    tokio::spawn(async move {
        media_upload::run_gc(media_gc_db, media_gc_store).await;
    });

    let internal_service_token = config::required("INTERNAL_SERVICE_TOKEN")?;
    if internal_service_token.trim().is_empty() {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "INTERNAL_SERVICE_TOKEN 不能为空",
        )
        .into());
    }

    let reflection = tonic_reflection::server::Builder::configure()
        .register_encoded_file_descriptor_set(include_bytes!(concat!(
            env!("OUT_DIR"),
            "/catalog_descriptor.bin"
        )))
        .build_v1()?;

    Server::builder()
        .add_service(CatalogServiceServer::with_interceptor(
            CatalogState { db, media },
            require_service_token(internal_service_token),
        ))
        .add_service(reflection)
        .serve(grpc_addr)
        .await?;

    Ok(())
}

/// 校验内部服务共享令牌；缺失 / 不一致都拒绝。
fn require_service_token(
    expected: String,
) -> impl FnMut(tonic::Request<()>) -> Result<tonic::Request<()>, tonic::Status> + Clone {
    move |request| {
        let presented = request
            .metadata()
            .get(common::metadata::SERVICE_TOKEN)
            .and_then(|value| value.to_str().ok());

        if presented == Some(expected.as_str()) {
            Ok(request)
        } else {
            Err(tonic::Status::unauthenticated("内部服务凭证不正确"))
        }
    }
}
