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

    let reflection = tonic_reflection::server::Builder::configure()
        .register_encoded_file_descriptor_set(include_bytes!(concat!(
            env!("OUT_DIR"),
            "/catalog_descriptor.bin"
        )))
        .build_v1()?;

    Server::builder()
        .add_service(CatalogServiceServer::new(CatalogState { db, media }))
        .add_service(reflection)
        .serve(grpc_addr)
        .await?;

    Ok(())
}
