mod grpc;
mod mailer;
mod model;
mod service;
mod store;

use common::telemetry::log_init;
use sea_orm::Database;
use std::error::Error;
use std::time::Duration;
use tonic::transport::Server;

use crate::grpc::IdentityState;
use crate::grpc::identity_service_server::IdentityServiceServer;
use crate::mailer::{Mailer, SmtpTls};
use crate::service::credential::login_attempt::{
    LOGIN_FAILURE_WINDOW_SECONDS, LoginAttemptStore,
};
use crate::service::credential::session::SessionStore;
use crate::service::credential::setup_token::SetupTokenStore;
use crate::store::login_audit;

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

    // 登录审计分区：启动时补一次，之后每天补一次
    if let Err(err) = login_audit::ensure_partitions(&db).await {
        tracing::error!(error = %err, "登录审计分区初始化失败");
    }

    let audit_db = db.clone();
    tokio::spawn(async move {
        let mut interval = tokio::time::interval(Duration::from_secs(24 * 60 * 60));
        interval.tick().await; // 第一次立即触发，启动时已经手动跑过

        loop {
            interval.tick().await;
            if let Err(err) = login_audit::ensure_partitions(&audit_db).await {
                tracing::error!(error = %err, "登录审计分区维护失败");
            }
        }
    });

    let ttl = ttl_seconds.parse::<u64>()?;
    let sessions = SessionStore::connect(&valkey_url, ttl).await?;
    let setup_tokens = SetupTokenStore::connect(&valkey_url, SETUP_TOKEN_TTL_SECONDS).await?;
    let login_attempts =
        LoginAttemptStore::connect(&valkey_url, LOGIN_FAILURE_WINDOW_SECONDS).await?;

    // 配置缺失 / 拼错都在启动时失败；这里不会真正连 SMTP
    let smtp_host = std::env::var("SMTP_HOST")?;
    let smtp_port: u16 = std::env::var("SMTP_PORT")?.parse()?;
    let smtp_tls = SmtpTls::parse(&std::env::var("SMTP_TLS")?)?;
    let mail_from = std::env::var("MAIL_FROM")?;
    let mailer = Mailer::new(&smtp_host, smtp_port, &mail_from, smtp_tls)?;
    let merchant_app_url = std::env::var("MERCHANT_APP_URL")?;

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
            mailer,
            merchant_app_url,
        }))
        .add_service(reflection)
        .serve(addr)
        .await?;

    Ok(())
}
