mod api;
pub mod config;
pub mod engines;
mod error;
mod upstream;

use std::{sync::Arc, time::Duration};

use axum::{
    extract::DefaultBodyLimit,
    routing::{get, post},
    Extension, Json, Router,
};
use serde::Serialize;
use stopdividingbyfour::{BundledCatalog, Model, ModelRegistry, ModelSpec};
use stopdividingbyfour_registry::{Error, ModelCatalog, ModelId, Registry, Scope};
use tokio::sync::Semaphore;

pub use config::{Config, UpstreamConfig, Upstreams};
pub use engines::hf::HfCache;

pub struct App {
    registry: Box<dyn ModelRegistry<ModelSpec, ()> + Send + Sync>,
    pub catalog: Arc<ModelCatalog>,
    pub hf_cache: HfCache,
    pub requests: Arc<Semaphore>,
    pub body_timeout: Duration,
    pub body_limit_bytes: usize,
    pub upstreams: Upstreams,
    /// Send requests that nothing local can count to the model's provider.
    pub count_api_fallback: bool,
}

impl App {
    pub fn new(
        catalog: ModelCatalog,
        hf_cache: HfCache,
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
            hf_cache,
            requests: Arc::new(Semaphore::new(max_concurrent_requests.max(1))),
            body_timeout,
            body_limit_bytes,
            upstreams,
            count_api_fallback: false,
        })
    }

    /// Install a fast, local lookup before provider rules and public discovery.
    /// Store failures become service errors and never disclose a private ID to the Hub.
    pub fn with_registry<E: 'static>(
        mut self,
        registry: impl ModelRegistry<ModelSpec, E> + Send + Sync + 'static,
    ) -> Self {
        self.registry = Box::new(registry.map_err(|_| ()));
        self
    }

    pub fn with_count_api_fallback(mut self, enabled: bool) -> Self {
        self.count_api_fallback = enabled;
        self
    }
}

pub fn router(state: Arc<App>) -> Router {
    let body_limit = state.body_limit_bytes;
    let mut app = Router::new()
        .route("/healthz", get(healthz))
        .route("/count", post(api::count::handler))
        .route("/v1/models/{operation}", post(api::gemini::handler))
        .route("/v1beta/models/{operation}", post(api::gemini::handler))
        .route(
            "/v1/chat/completions/input_tokens",
            post(api::openai::chat_completions),
        )
        .route("/v1/responses/input_tokens", post(api::openai::handler))
        .route("/v1/messages/count_tokens", post(api::anthropic::handler));

    for (path, upstream) in [
        (
            "/v1/passthrough/responses/input_tokens",
            &state.upstreams.openai,
        ),
        (
            "/v1/passthrough/mistral/responses/input_tokens",
            &state.upstreams.mistral,
        ),
    ] {
        if let Some(upstream) = upstream {
            app = app.route(
                path,
                post(api::passthrough::responses_handler)
                    .layer(Extension(Arc::new(upstream.clone()))),
            );
        }
    }
    if let Some(upstream) = &state.upstreams.grok {
        app = app.route(
            "/v1/passthrough/tokenize-text",
            post(api::passthrough::grok_handler).layer(Extension(Arc::new(upstream.clone()))),
        );
    }
    if let Some(upstream) = &state.upstreams.anthropic {
        app = app.route(
            "/v1/passthrough/messages/count_tokens",
            post(api::passthrough::anthropic_handler).layer(Extension(Arc::new(upstream.clone()))),
        );
    }

    if let Some(upstream) = &state.upstreams.gemini {
        let upstream = Arc::new(upstream.clone());
        for version in ["v1", "v1beta"] {
            app = app.route(
                &format!("/{version}/passthrough/models/{{operation}}"),
                post(api::passthrough::gemini_handler)
                    .route_layer(Extension(version))
                    .layer(Extension(upstream.clone())),
            );
        }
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
