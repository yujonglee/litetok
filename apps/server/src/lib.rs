mod api;
pub mod config;
mod error;
mod estimate;
mod upstream;

use std::{sync::Arc, time::Duration};

use axum::{extract::DefaultBodyLimit, routing::get, Json, Router};
use serde::Serialize;
use stopdividingbyfour::{BundledCatalog, Model, ModelRegistry, ModelSpec};
use stopdividingbyfour_registry::{Error, ModelCatalog, ModelId, Registry, Scope};
use tokio::sync::Semaphore;

pub use config::{Config, UpstreamConfig, Upstreams};

pub struct App {
    registry: Box<dyn ModelRegistry<ModelSpec, ()> + Send + Sync>,
    pub catalog: Arc<ModelCatalog>,
    pub requests: Arc<Semaphore>,
    pub body_timeout: Duration,
    pub body_limit_bytes: usize,
    pub upstreams: Upstreams,
}

impl App {
    pub fn new(
        catalog: ModelCatalog,
        max_concurrent_requests: usize,
        body_limit_bytes: usize,
        body_timeout: Duration,
        upstreams: Upstreams,
    ) -> stopdividingbyfour_registry::Result<Self> {
        let weights = Registry::from_manifests(BundledCatalog::training_manifests())?;
        catalog.validate_estimators(&weights)?;
        for (id, _) in catalog.models() {
            let resolved = ModelId::new(id)
                .and_then(|model| catalog.resolve_text(model))
                .expect("validated catalog model");
            if resolved
                .tokenizer
                .estimator
                .as_ref()
                .is_some_and(|policy| policy.scope == Scope::SingleUserRequest)
                && Model::from_spec(id, &resolved.spec(id)).is_err()
            {
                return Err(Error::UncompiledRequestModel(id.into()));
            }
        }
        Ok(Self {
            registry: Box::new(|_: &str| Ok(None)),
            catalog: Arc::new(catalog),
            requests: Arc::new(Semaphore::new(max_concurrent_requests.max(1))),
            body_timeout,
            body_limit_bytes,
            upstreams,
        })
    }

    /// Install a fast, local lookup before the local catalog.
    /// Store failures become service errors.
    pub fn with_registry<E: 'static>(
        mut self,
        registry: impl ModelRegistry<ModelSpec, E> + Send + Sync + 'static,
    ) -> Self {
        self.registry = Box::new(registry.map_err(|_| ()));
        self
    }
}

pub fn router(state: Arc<App>) -> Router {
    Router::new()
        .route("/healthz", get(healthz))
        .merge(api::routes(&state.upstreams))
        .layer(DefaultBodyLimit::max(state.body_limit_bytes))
        .with_state(state)
}

#[derive(Serialize)]
struct HealthResponse {
    status: &'static str,
}

async fn healthz() -> Json<HealthResponse> {
    Json(HealthResponse { status: "ok" })
}
