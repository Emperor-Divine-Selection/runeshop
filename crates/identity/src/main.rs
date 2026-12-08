mod grpc;
mod mailer;
mod model;
mod outbox;
mod service;
mod state;
mod store;

use common::{config, telemetry::log_init};
use media::{MediaConfig, MediaStore};
use sea_orm::Database;
use std::error::Error;
use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Duration;
use tonic::transport::Server;

use crate::grpc::identity_service_server::IdentityServiceServer;
use crate::mailer::{Mailer, SmtpTls};
use crate::model::sea_orm_active_enums::PermissionScope;
use crate::service::credential::login_attempt::{LOGIN_FAILURE_WINDOW_SECONDS, LoginAttemptStore};
use crate::service::credential::session::SessionStore;
use crate::service::credential::setup_token::SetupTokenStore;
use crate::state::IdentityState;
use crate::store::login_audit;

/// 邀请链接的有效期（§11.4：7 天）。
const SETUP_TOKEN_TTL_SECONDS: u64 = 7 * 24 * 60 * 60;

#[tokio::main]
async fn main() {
    if let Err(err) = run().await {
        eprintln!("启动失败：{err}");
        std::process::exit(1);
    }
}

async fn run() -> Result<(), Box<dyn Error>> {
    dotenvy::dotenv().ok();
    log_init("identity");

    let database_url = config::required("POSTGRES_URL_IDENTITY")?;
    let valkey_url = config::required("VALKEY_URL")?;
    let ttl: u64 = config::parse_required("SESSION_TTL_SECONDS", "整数（单位：秒）")?;
    let grpc_addr: SocketAddr =
        config::parse_required("IDENTITY_GRPC_ADDR", "地址（例如 127.0.0.1:50051）")?;

    let db = Database::connect(&database_url).await?;

    // 媒体库只建客户端，不发网络请求；第一次上传时才连 Garage。
    let media = Arc::new(MediaStore::new(MediaConfig::from_env()?)?);

    // 幂等：operators 非空就跳过；没配 BOOTSTRAP_ADMIN_* 只记 warn
    crate::service::operator::bootstrap_super_admin(&db).await?;

    // 权限目录以数据库为准；启动时确认迁移已经执行、种子可读
    for scope in [PermissionScope::Merchant, PermissionScope::Operator] {
        match crate::store::permission::list_by_scope(&db, scope.clone()).await {
            Ok(items) => tracing::info!(
                scope = ?scope,
                count = items.len(),
                "权限目录已加载（permissions）"
            ),
            Err(err) => tracing::error!(
                scope = ?scope,
                error = %err,
                "读取权限目录失败（permissions）"
            ),
        }
    }

    // 登录审计分区：启动时补一次，之后每天补一次
    if let Err(err) = login_audit::ensure_partitions(&db).await {
        tracing::error!(error = %err, "登录记录表初始化失败（login_audits）");
    }

    let audit_db = db.clone();
    tokio::spawn(async move {
        let mut interval = tokio::time::interval(Duration::from_secs(24 * 60 * 60));
        interval.tick().await; // 第一次立即触发，启动时已经手动跑过

        loop {
            interval.tick().await;
            if let Err(err) = login_audit::ensure_partitions(&audit_db).await {
                tracing::error!(error = %err, "登录记录表每日维护失败（login_audits）");
            }
        }
    });

    let sessions = SessionStore::connect(&valkey_url, ttl).await?;
    let setup_tokens = SetupTokenStore::connect(&valkey_url, SETUP_TOKEN_TTL_SECONDS).await?;
    let login_attempts =
        LoginAttemptStore::connect(&valkey_url, LOGIN_FAILURE_WINDOW_SECONDS).await?;

    let publisher_db = db.clone();
    let publisher_valkey_url = valkey_url.clone();
    tokio::spawn(async move {
        outbox::run(publisher_db, publisher_valkey_url).await;
    });

    // 配置缺失 / 拼错都在启动时失败；这里不会真正连 SMTP
    let smtp_host = config::required("SMTP_HOST")?;
    let smtp_port: u16 = config::parse_required("SMTP_PORT", "端口号（0-65535）")?;
    let smtp_tls = SmtpTls::parse(&config::required("SMTP_TLS")?)?;
    let mail_from = config::required("MAIL_FROM")?;
    let mailer = Mailer::new(&smtp_host, smtp_port, &mail_from, smtp_tls)?;
    let merchant_app_url = config::required("MERCHANT_APP_URL")?;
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
            "/identity_descriptor.bin"
        )))
        .build_v1()?;

    Server::builder()
        .add_service(IdentityServiceServer::with_interceptor(
            IdentityState {
                db,
                sessions,
                setup_tokens,
                login_attempts,
                mailer,
                merchant_app_url,
                media,
            },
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
