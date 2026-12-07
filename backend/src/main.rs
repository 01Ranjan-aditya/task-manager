use std::{sync::Arc, time::Duration};

use anyhow::Context;
use sqlx::postgres::PgPoolOptions;
use task_api::{cache::TaskCache, config::Config, mailer::Mailer, AppState};
use tracing_subscriber::EnvFilter;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    dotenvy::dotenv().ok();

    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| EnvFilter::new("info,task_api=debug,tower_http=info")),
        )
        .init();

    let config = Config::from_env()?;

    let db = PgPoolOptions::new()
        .max_connections(10)
        .acquire_timeout(Duration::from_secs(5))
        .connect(&config.database_url)
        .await
        .context("failed to connect to Postgres (is `docker compose up -d` running?)")?;

    // Migrations are embedded at compile time and applied on startup.
    // `sqlx migrate run` (sqlx-cli) works too; both use the same `_sqlx_migrations` table.
    sqlx::migrate!("./migrations")
        .run(&db)
        .await
        .context("failed to run database migrations")?;

    let cache = TaskCache::connect(config.redis_url.as_deref()).await;
    tracing::info!(backend = cache.backend_name(), "task cache ready");

    if config.is_development() {
        tracing::warn!("APP_ENV=development: /seed/users and /dev/* endpoints are enabled");
    }

    let bind_addr = config.bind_addr.clone();
    let state = AppState {
        db,
        cache,
        mailer: Mailer::default(),
        config: Arc::new(config),
    };

    let app = task_api::build_app(state);
    let listener = tokio::net::TcpListener::bind(&bind_addr)
        .await
        .with_context(|| format!("failed to bind {bind_addr}"))?;
    tracing::info!("API listening on http://{}", listener.local_addr()?);

    axum::serve(listener, app)
        .with_graceful_shutdown(shutdown_signal())
        .await?;
    Ok(())
}

async fn shutdown_signal() {
    let _ = tokio::signal::ctrl_c().await;
    tracing::info!("shutting down");
}
