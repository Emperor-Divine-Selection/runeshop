mod grpc;
mod model;
mod service;
mod store;

use common::telemetry::log_init;
use sea_orm::Database;
use std::error::Error;
use tonic::transport::Server;

use crate::grpc::IdentityState;
use crate::grpc::identity_service_server::IdentityServiceServer;
use crate::service::credential::login_attempt::{
    LOGIN_FAILURE_WINDOW_SECONDS, LoginAttemptStore,
};
use crate::service::credential::session::SessionStore;
use crate::service::credential::setup_token::SetupTokenStore;

/// 邀请链接的有效期（§11.4：7 天）。
const SETUP_TOKEN_TTL_SECONDS: u64 = 7 * 24 * 60 * 60;

#[tokio::main]
async fn main() -> Result<(), Box<dyn Error>> {
    dotenvy::dotenv().ok();
    log_init("identity");

    let database_url = std::env::var("POSTGRES_URL_IDENTITY")?;
    let valkey_url = std::env::var("VALKEY_URL")?;
    let ttl_seconds = std::env::var("SESSION_TTL_SECONDS")?;
    let grpc_addr = std::env::var("IDENTITY_GRPC_ADDR")?;

    let db = Database::connect(&database_url).await?;

    // 幂等：operators 非空就跳过；没配 BOOTSTRAP_ADMIN_* 只记 warn
    crate::service::operator::bootstrap_super_admin(&db).await?;

    let ttl = ttl_seconds.parse::<u64>()?;
    let sessions = SessionStore::connect(&valkey_url, ttl).await?;
    let setup_tokens = SetupTokenStore::connect(&valkey_url, SETUP_TOKEN_TTL_SECONDS).await?;
    let login_attempts =
        LoginAttemptStore::connect(&valkey_url, LOGIN_FAILURE_WINDOW_SECONDS).await?;

    let reflection = tonic_reflection::server::Builder::configure()
        .register_encoded_file_descriptor_set(include_bytes!(concat!(
            env!("OUT_DIR"),
            "/identity_descriptor.bin"
        )))
        .build_v1()?;

    let addr: std::net::SocketAddr = grpc_addr.parse()?;

    Server::builder()
        .add_service(IdentityServiceServer::new(IdentityState {
            db,
            sessions,
            setup_tokens,
            login_attempts,
        }))
        .add_service(reflection)
        .serve(addr)
        .await?;

    Ok(())
}
