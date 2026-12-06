use std::sync::Arc;

use anyhow::Context;
use kopagrid_api::config::Config;
use kopagrid_api::state::AppState;
use kopagrid_api::{build_router, db};
use tokio::net::TcpListener;
use tracing_subscriber::layer::SubscriberExt;
use tracing_subscriber::util::SubscriberInitExt;
use tracing_subscriber::EnvFilter;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    load_env();
    init_tracing();

    let config = Config::from_env().context("invalid configuration")?;
    let address = config.socket_addr().context("invalid listen address")?;
    let pool = db::connect(&config).await?;

    tracing::info!(
        database_connections = config.database_max_connections,
        run_migrations = config.run_migrations,
        "database ready"
    );

    let state = AppState {
        pool,
        config: Arc::new(config),
    };
    let app = build_router(state);
    let listener = TcpListener::bind(address)
        .await
        .with_context(|| format!("failed to bind {address}"))?;

    tracing::info!(%address, "KopaGrid API listening");
    axum::serve(listener, app)
        .with_graceful_shutdown(shutdown_signal())
        .await
        .context("server error")?;

    Ok(())
}

fn load_env() {
    // Support both `cargo run` from the workspace root (backend/.env) and
    // from the backend directory (.env).
    if dotenvy::dotenv().is_ok() {
        return;
    }
    dotenvy::from_filename("backend/.env").ok();
}

fn init_tracing() {
    let filter = EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| EnvFilter::new("kopagrid_api=info,tower_http=info,sqlx=warn"));

    tracing_subscriber::registry()
        .with(filter)
        .with(tracing_subscriber::fmt::layer())
        .init();
}

async fn shutdown_signal() {
    let ctrl_c = async {
        tokio::signal::ctrl_c()
            .await
            .expect("failed to install Ctrl+C handler");
    };

    #[cfg(unix)]
    let terminate = async {
        tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())
            .expect("failed to install SIGTERM handler")
            .recv()
            .await;
    };

    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();

    tokio::select! {
        _ = ctrl_c => {},
        _ = terminate => {},
    }

    tracing::info!("shutdown signal received");
}
