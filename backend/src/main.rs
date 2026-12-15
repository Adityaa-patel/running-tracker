use std::sync::Arc;

use axum::{
    extract::DefaultBodyLimit,
    routing::get,
    Router,
};
use sqlx::postgres::PgPoolOptions;
use tower_http::{
    compression::CompressionLayer,
    cors::{AllowOrigin, Any, CorsLayer},
    trace::TraceLayer,
};
use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt};

use veloce::{
    config::Config,
    routes,
    state::AppState,
    storage::Storage,
    workers,
};

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    dotenvy::dotenv().ok();

    tracing_subscriber::registry()
        .with(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "veloce=debug,tower_http=info".into()),
        )
        .with(tracing_subscriber::fmt::layer())
        .init();

    let config = Arc::new(Config::from_env()?);

    let db = PgPoolOptions::new()
        .max_connections(24)
        .min_connections(2)
        .acquire_timeout(std::time::Duration::from_secs(8))
        .connect(&config.database_url)
        .await?;

    let redis_client = redis::Client::open(config.redis_url.clone())?;
    let redis = redis::aio::ConnectionManager::new(redis_client.clone()).await?;

    let storage = Storage::new(&config).await;
    if let Err(err) = storage.ensure_bucket().await {
        tracing::warn!(%err, "object storage bucket is not ready; uploads will fail until it is");
    }

    let (matcher_tx, matcher_rx) = tokio::sync::mpsc::channel(256);
    let state = AppState {
        db,
        redis,
        redis_client,
        storage,
        config: config.clone(),
        matcher_tx,
    };

    tokio::spawn(workers::segment_worker(state.clone(), matcher_rx));

    let cors = if config.cors_origin.trim() == "*" {
        CorsLayer::new()
            .allow_origin(Any)
            .allow_credentials(false)
            .allow_methods(Any)
            .allow_headers(Any)
    } else {
        let origins = config
            .cors_origin
            .split(',')
            .map(str::trim)
            .filter(|origin| !origin.is_empty())
            .map(|origin| origin.parse::<http::HeaderValue>())
            .collect::<Result<Vec<_>, _>>()?;

        CorsLayer::new()
            .allow_origin(AllowOrigin::list(origins))
            .allow_credentials(true)
            .allow_methods([
                http::Method::GET,
                http::Method::POST,
                http::Method::PATCH,
                http::Method::DELETE,
                http::Method::OPTIONS,
            ])
            .allow_headers([
                http::header::AUTHORIZATION,
                http::header::CONTENT_TYPE,
                http::header::ACCEPT,
                http::header::ORIGIN,
                http::header::USER_AGENT,
                http::HeaderName::from_static("x-requested-with"),
            ])
    };

    let app = Router::new()
        .route("/healthz", get(routes::health))
        .nest("/api/v1", routes::router())
        .layer(DefaultBodyLimit::max(128 * 1024 * 1024))
        .layer(CompressionLayer::new())
        .layer(TraceLayer::new_for_http())
        .layer(cors)
        .with_state(state);

    let listener = tokio::net::TcpListener::bind(("0.0.0.0", config.port)).await?;
    tracing::info!(port = config.port, "veloce api listening");
    axum::serve(listener, app).await?;
    Ok(())
}
