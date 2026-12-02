use tracing_subscriber::EnvFilter;

pub fn log_init(service: &'static str) {
    // 默认只保留应用日志：sqlx 把每条 SQL 都打在 INFO，log 会被 SQL 淹没。
    // 想看 SQL：RUST_LOG=info,sqlx=info cargo run -p identity
    let filter = EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| EnvFilter::new("info,sqlx=warn"));

    tracing_subscriber::fmt().with_env_filter(filter).init();
    tracing::info!(service, "logging ready")
}
