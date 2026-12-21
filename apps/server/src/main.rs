mod cache;
#[cfg(test)]
mod tests;

use std::{env, path::PathBuf, sync::Arc, time::Duration};

use axum::{
    extract::{FromRequest, Request, State},
    http::StatusCode,
    response::{IntoResponse, Response},
    routing::post,
    Json, Router,
};
use serde::{Deserialize, Serialize};
use stopdividingbyfour::Tokenizer;
use stopdividingbyfour_registry::{LabelSource, ModelCatalog, ModelId, ModelResolver};
use stopdividingbyfour_tokenizers::count_raw;
use tokio::{net::TcpListener, sync::Semaphore, task::spawn_blocking};

use cache::TokenizerCache;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let address = env::var("BIND_ADDR").unwrap_or_else(|_| "127.0.0.1:3000".into());
    let catalog = env::var_os("TOKENIZER_CATALOG_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| ModelCatalog::bundled_dir().to_owned());
    let directory = env::var_os("TOKENIZER_CACHE_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| "target/tokenizers".into());
    let capacity = env::var("TOKENIZER_CACHE_BYTES")
        .map_or(Ok(128 * 1024 * 1024), |value| value.parse::<u64>())?;
    let cache = TokenizerCache::new(directory, capacity, Duration::from_secs(15 * 60));
    let state = Arc::new(App::new(ModelCatalog::read(&catalog)?, cache));
    let listener = TcpListener::bind(address).await?;
    eprintln!("Listening on {}", listener.local_addr()?);
    let app = router(state.clone());
    tokio::spawn(async move { state.cache.maintain().await });
    axum::serve(listener, app).await?;
    Ok(())
}

struct App {
    catalog: ModelCatalog,
    cache: TokenizerCache,
    requests: Arc<Semaphore>,
}

fn router(state: Arc<App>) -> Router {
    Router::new().route("/count", post(count)).with_state(state)
}

#[derive(Clone, Copy, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
enum Mode {
    Estimate,
    Exact,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CountRequest {
    model: Option<String>,
    tokenizer: Option<String>,
    mode: Mode,
    text: String,
}

#[derive(Serialize)]
struct CountResponse {
    tokenizer: String,
    mode: Mode,
    count: usize,
}

enum Counter {
    Estimate(Tokenizer),
    Bundled(Tokenizer),
    HuggingFace(tokenizers::Tokenizer),
}

impl App {
    fn new(catalog: ModelCatalog, cache: TokenizerCache) -> Self {
        Self {
            catalog,
            cache,
            requests: Arc::new(Semaphore::new(32)),
        }
    }

    async fn counter(
        &self,
        name: &str,
        model: Option<&str>,
        mode: Mode,
    ) -> Result<Counter, ApiError> {
        let compiled = Tokenizer::from_name(name).ok();
        let entry = self.catalog.get(name);
        if compiled.is_none() && entry.is_none() {
            return Err(ApiError::Unknown);
        }
        if let Mode::Estimate = mode {
            return compiled.map(Counter::Estimate).ok_or(ApiError::Unsupported);
        }
        let mut sources = model.map_or(&[][..], |id| self.catalog.checkpoints(id));
        if sources.is_empty() {
            if let Some(tokenizer) = compiled.filter(|t| t.supports_exact()) {
                return Ok(Counter::Bundled(tokenizer));
            }
            let group = entry
                .and_then(|entry| entry.label_source.as_ref())
                .ok_or(ApiError::Unsupported)?;
            sources = match group {
                LabelSource::HuggingFace { repo, .. } => self.catalog.checkpoints(repo),
                _ => return Err(ApiError::Unsupported),
            };
        }
        let Some(LabelSource::HuggingFace { file, sha256, .. }) = sources.first() else {
            return Err(ApiError::Unsupported);
        };
        // Mistral's tekken.json uses a different schema from Hugging Face tokenizer.json.
        if !file.ends_with(".json") || file.rsplit('/').next() == Some("tekken.json") {
            return Err(ApiError::Unsupported);
        }
        let urls = sources.iter().filter_map(|source| match source {
            LabelSource::HuggingFace { repo, revision, .. } => Some(format!(
                "https://huggingface.co/{repo}/resolve/{revision}/{file}"
            )),
            _ => None,
        });
        self.cache
            .get(sha256, urls)
            .await
            .map(Counter::HuggingFace)
            .map_err(|error| {
                eprintln!("Failed to load {name}: {error}");
                ApiError::Unavailable
            })
    }
}

async fn count(
    State(app): State<Arc<App>>,
    request: Request,
) -> Result<Json<CountResponse>, ApiError> {
    let permit = app
        .requests
        .clone()
        .try_acquire_owned()
        .map_err(|_| ApiError::Busy)?;
    let body = tokio::time::timeout(Duration::from_secs(30), Json::from_request(request, &()))
        .await
        .map_err(|_| ApiError::Timeout)?;
    let Json(CountRequest {
        model,
        tokenizer,
        mode,
        text,
    }) = body.map_err(|e| ApiError::Json(e.status()))?;
    let tokenizer = match (model.as_deref(), tokenizer) {
        (Some(model), None) => ModelId::new(model)
            .and_then(|id| app.catalog.resolve(id))
            .ok_or(ApiError::Unknown)?
            .to_string(),
        (None, Some(name)) => name,
        _ => return Err(ApiError::Selector),
    };
    let counter = app.counter(&tokenizer, model.as_deref(), mode).await?;
    let count = spawn_blocking(move || {
        let _permit = permit;
        match counter {
            Counter::Estimate(t) => Ok(t.count_estimate(text.as_str())),
            Counter::Bundled(t) => t.count_exact(text.as_str()).map_err(|_| ApiError::Internal),
            Counter::HuggingFace(t) => count_raw(&t, &text).map_err(|_| ApiError::Internal),
        }
    })
    .await
    .map_err(|_| ApiError::Internal)??;
    Ok(Json(CountResponse {
        tokenizer,
        mode,
        count,
    }))
}

enum ApiError {
    Json(StatusCode),
    Selector,
    Unknown,
    Unsupported,
    Unavailable,
    Busy,
    Timeout,
    Internal,
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        #[derive(Serialize)]
        struct ErrorBody {
            error: &'static str,
        }

        let (status, error) = match self {
            Self::Json(status) => (status, "invalid JSON request"),
            Self::Selector => (
                StatusCode::BAD_REQUEST,
                "provide exactly one of model or tokenizer",
            ),
            Self::Unknown => (StatusCode::NOT_FOUND, "unknown model or tokenizer"),
            Self::Unsupported => (
                StatusCode::UNPROCESSABLE_ENTITY,
                "mode unavailable for this tokenizer",
            ),
            Self::Unavailable => (StatusCode::SERVICE_UNAVAILABLE, "could not load tokenizer"),
            Self::Busy => (StatusCode::SERVICE_UNAVAILABLE, "server busy"),
            Self::Timeout => (StatusCode::REQUEST_TIMEOUT, "request body timed out"),
            Self::Internal => (StatusCode::INTERNAL_SERVER_ERROR, "token counting failed"),
        };
        (status, Json(ErrorBody { error })).into_response()
    }
}
