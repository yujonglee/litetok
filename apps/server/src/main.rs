mod api;
mod cache;
mod config;
mod engine;
mod error;
#[cfg(test)]
mod tests;

use std::{sync::Arc, time::Duration};

use axum::{
    extract::DefaultBodyLimit,
    routing::{get, post},
    Json, Router,
};
use serde::Serialize;
use stopdividingbyfour_registry::ModelCatalog;
use tokio::{net::TcpListener, sync::Semaphore};

use cache::TokenizerCache;
use config::{Config, UpstreamConfig};

pub struct App {
    pub catalog: ModelCatalog,
    pub cache: TokenizerCache,
    pub requests: Arc<Semaphore>,
    pub body_timeout: Duration,
    pub body_limit_bytes: usize,
    pub openai_upstream: Option<UpstreamConfig>,
    pub anthropic_upstream: Option<UpstreamConfig>,
}

impl App {
    pub fn new(
        catalog: ModelCatalog,
        cache: TokenizerCache,
        max_concurrent_requests: usize,
        body_limit_bytes: usize,
        body_timeout: Duration,
        openai_upstream: Option<UpstreamConfig>,
        anthropic_upstream: Option<UpstreamConfig>,
    ) -> Self {
        Self {
            catalog,
            cache,
            requests: Arc::new(Semaphore::new(max_concurrent_requests.max(1))),
            body_timeout,
            body_limit_bytes,
            openai_upstream,
            anthropic_upstream,
        }
    }
}

pub fn router(state: Arc<App>) -> Router {
    let body_limit = state.body_limit_bytes;
    let mut app = Router::new()
        .route("/healthz", get(healthz))
        .route("/count", post(api::count::handler))
        .route("/v1/responses/input_tokens", post(api::openai::handler))
        .route("/v1/messages/count_tokens", post(api::anthropic::handler));

    if state.openai_upstream.is_some() {
        app = app.route(
            "/v1/passthrough/responses/input_tokens",
            post(api::passthrough::openai_handler),
        );
    }
    if state.anthropic_upstream.is_some() {
        app = app.route(
            "/v1/passthrough/messages/count_tokens",
            post(api::passthrough::anthropic_handler),
        );
    }

    app.layer(DefaultBodyLimit::max(body_limit))
        .with_state(state)
}

#[derive(Serialize)]
struct HealthResponse {
    status: &'static str,
}

async fn healthz() -> Json<HealthResponse> {
    Json(HealthResponse { status: "ok" })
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

    tokio::select! {
        () = ctrl_c => {}
        () = terminate => {}
    }
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let config = Config::from_env()?;
    let catalog = ModelCatalog::read(&config.catalog_dir)?;
    let cache = TokenizerCache::new(
        config.cache_dir,
        config.cache_bytes,
        config.cache_idle,
        config.max_concurrent_loads,
    );
    let state = Arc::new(App::new(
        catalog,
        cache,
        config.max_concurrent_requests,
        config.body_limit_bytes,
        config.body_timeout,
        config.openai_upstream,
        config.anthropic_upstream,
    ));
    let listener = TcpListener::bind(&config.bind_addr).await?;
    eprintln!("Listening on {}", listener.local_addr()?);
    let app = router(state.clone());
    let maintenance = tokio::spawn(async move { state.cache.maintain().await });
    axum::serve(listener, app)
        .with_graceful_shutdown(shutdown_signal())
        .await?;
    maintenance.abort();
    Ok(())
}
