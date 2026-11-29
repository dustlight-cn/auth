use auth_server::api;
use auth_server::config::Config;
use auth_server::state::AppState;
use tracing_subscriber::EnvFilter;

#[tokio::main]
async fn main() {
    let config = match Config::load() {
        Ok(config) => config,
        Err(error) => {
            eprintln!("configuration error: {error}");
            std::process::exit(1);
        }
    };
    let filter = EnvFilter::try_new(&config.log.level).unwrap_or_else(|_| EnvFilter::new("info"));
    tracing_subscriber::fmt().with_env_filter(filter).init();

    let host = config.server.host.clone();
    let port = config.server.port;
    let state = match AppState::build(config).await {
        Ok(state) => state,
        Err(error) => {
            tracing::error!("cannot start: {error}");
            std::process::exit(1);
        }
    };
    auth_server::settings::spawn_refresh(state.clone(), std::time::Duration::from_secs(1));
    if state.cfg.codes.dev_expose {
        // A test instance that shares the production bucket can delete real avatars/logos:
        // the suites upload and remove media by id.
        tracing::warn!(
            prefix = %state.cfg.storage.s3.prefix,
            "dev code exposure is enabled on this instance; keep AUTH_S3_PREFIX separate from production"
        );
    }
    // warn (do not fail) when the seeded root password was never changed
    if let Ok(Some((hash,))) =
        sqlx::query_as::<_, (String,)>("SELECT password_hash FROM users WHERE id = 0")
            .fetch_optional(&state.db)
            .await
    {
        if auth_server::authn::verify_password("123456", &hash) {
            tracing::warn!(
                "root still uses the seeded password (123456); change it in the console (Security)"
            );
        }
    }
    let app = api::router(state);
    let addr = format!("{host}:{port}");
    let listener = match tokio::net::TcpListener::bind(&addr).await {
        Ok(listener) => listener,
        Err(error) => {
            tracing::error!("cannot bind {addr}: {error}");
            std::process::exit(1);
        }
    };
    tracing::info!(address = %addr, "auth-server v2 listening");
    if let Err(error) = axum::serve(listener, app)
        .with_graceful_shutdown(shutdown_signal())
        .await
    {
        tracing::error!("server error: {error}");
    }
}

async fn shutdown_signal() {
    let ctrl_c = async {
        let _ = tokio::signal::ctrl_c().await;
    };
    #[cfg(unix)]
    let terminate = async {
        if let Ok(mut signal) =
            tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())
        {
            signal.recv().await;
        }
    };
    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();
    tokio::select! { _ = ctrl_c => {}, _ = terminate => {} }
    tracing::info!("shutdown signal received");
}
