pub mod api;
pub mod estimate;
pub mod hf;
pub mod tiktoken;

use axum::body::Bytes;
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use stopdividingbyfour::{
    providers::{Error as ProviderError, ProviderRequest},
    ContentPart, Countable, Flattened, ImageCounter, Item, ModelRegistry, Request,
};
use stopdividingbyfour_registry::{CountProvider, LabelSource, ModelId};
use stopdividingbyfour_tokenizers::resolver::{Local, ResolvedModel};
use strum::{EnumString, IntoStaticStr};
use tokio::{sync::OwnedSemaphorePermit, task::spawn_blocking};

use self::{
    api::ApiCounter,
    estimate::EstimateCounter,
    hf::{FileCounter, FilePin, HfCache},
    tiktoken::TiktokenCounter,
};
use crate::{error::ApiError, upstream::AnthropicHeaders, App};

const INLINE_ESTIMATE_BYTES: usize = 64 * 1024;

#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize, Serialize, EnumString, IntoStaticStr,
)]
#[serde(rename_all = "lowercase")]
#[strum(serialize_all = "lowercase")]
pub enum Mode {
    #[default]
    Auto,
    Estimate,
    Exact,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, IntoStaticStr)]
#[serde(rename_all = "lowercase")]
#[strum(serialize_all = "lowercase")]
pub enum ResolvedMode {
    Estimate,
    Exact,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, IntoStaticStr)]
#[serde(rename_all = "lowercase")]
#[strum(serialize_all = "lowercase")]
pub enum EngineKind {
    Estimate,
    Tiktoken,
    HuggingFace,
    Tekken,
    SentencePiece,
    /// The provider's counting endpoint.
    Api,
}

#[derive(Clone, Copy)]
pub enum Selector<'a> {
    Model(&'a str),
    Tokenizer(&'a str),
}

#[derive(Clone)]
pub enum Counter {
    Estimate(EstimateCounter),
    Tiktoken(TiktokenCounter),
    File(FileCounter),
}

impl Counter {
    pub const fn engine(&self) -> EngineKind {
        match self {
            Self::Estimate(_) => EngineKind::Estimate,
            Self::Tiktoken(_) => EngineKind::Tiktoken,
            Self::File(counter) => counter.engine(),
        }
    }

    pub const fn resolved_mode(&self) -> ResolvedMode {
        match self {
            Self::Estimate(_) => ResolvedMode::Estimate,
            Self::Tiktoken(_) | Self::File(_) => ResolvedMode::Exact,
        }
    }

    /// Text and framing tokens.
    pub fn count(&self, input: &impl Request) -> Result<usize, ApiError> {
        match self {
            Self::Estimate(counter) => counter.count(input),
            Self::Tiktoken(counter) => Ok(counter.count(&Flattened(input))),
            Self::File(counter) => counter
                .count(&Flattened(input))
                .map_err(|_| ApiError::Internal),
        }
    }
}

#[derive(Serialize)]
pub struct CountResult {
    pub tokenizer: String,
    pub mode: ResolvedMode,
    pub engine: EngineKind,
    pub count: usize,
}

/// A parsed provider request with what is needed to forward it.
pub struct ProviderBody<B> {
    pub body: B,
    pub raw: Bytes,
    pub headers: AnthropicHeaders,
}

enum ExactSource<'a> {
    Tiktoken(TiktokenCounter),
    File(FilePin<'a>),
}

impl App {
    /// Resolve the selection once for every counting mode, including API fallback.
    pub(crate) async fn resolve(
        &self,
        selector: Selector<'_>,
        mode: Mode,
    ) -> Result<Arc<ResolvedModel>, ApiError> {
        let local = Local(&self.catalog);
        let id = match selector {
            Selector::Tokenizer(name) => {
                let spec = stopdividingbyfour::ModelSpec::text(name).ok_or(ApiError::Unknown)?;
                if self.catalog.get(name).is_none() {
                    return Err(ApiError::Unknown);
                }
                return local.bind(spec).map(Arc::new).ok_or(ApiError::Unsupported);
            }
            Selector::Model(id) => id,
        };
        ModelId::new(id).ok_or(ApiError::Unknown)?;
        if let Some(spec) = self
            .registry
            .lookup(id)
            .map_err(|_| ApiError::Unavailable)?
        {
            return local.bind(spec).map(Arc::new).ok_or(ApiError::Unsupported);
        }
        if let Some(mut resolved) = local.lookup(id).map_err(|_| ApiError::Internal)? {
            if let Ok(image) = ImageCounter::from_model(id) {
                resolved.spec = resolved.spec.with_image(image.id());
            }
            return Ok(Arc::new(resolved));
        }
        self.hf_cache.resolve(&self.catalog, id, mode).await
    }
}

fn estimator(resolved: &ResolvedModel, id: Option<&str>) -> Option<EstimateCounter> {
    EstimateCounter::resolve(
        resolved.estimator.as_ref()?,
        id.map(|id| (id, &resolved.spec)),
    )
}

pub async fn resolve_counter(
    resolved: &ResolvedModel,
    hf_cache: &HfCache,
    selector: Selector<'_>,
    mode: Mode,
) -> Result<(String, Counter), ApiError> {
    let name = resolved.tokenizer.clone();
    if mode != Mode::Estimate {
        if let Some(tokenizer) = &resolved.loaded {
            return Ok((
                name,
                Counter::File(FileCounter::HuggingFace(tokenizer.clone())),
            ));
        }
    } else if resolved.verification_pending() {
        return Err(ApiError::Unavailable);
    }
    let sources = resolved.sources.as_slice();
    let estimate = || {
        estimator(
            resolved,
            match selector {
                Selector::Model(id) => Some(id),
                Selector::Tokenizer(_) => None,
            },
        )
    };

    if mode == Mode::Estimate {
        return estimate()
            .map(|counter| (name, Counter::Estimate(counter)))
            .ok_or(ApiError::Unsupported);
    }

    if let Some(source) = select_exact_source(sources) {
        let counter = match source {
            ExactSource::Tiktoken(counter) => Counter::Tiktoken(counter),
            ExactSource::File(pin) => {
                hf_cache
                    .load(pin)
                    .await
                    .map(Counter::File)
                    .map_err(|error| {
                        eprintln!("Failed to load {name}: {error}");
                        ApiError::Unavailable
                    })?
            }
        };
        return Ok((name, counter));
    }

    if mode == Mode::Auto {
        return estimate()
            .map(|counter| (name, Counter::Estimate(counter)))
            .ok_or(ApiError::Unsupported);
    }

    Err(ApiError::Unsupported)
}

/// Whether [`resolve_counter`] has a tokenizer or estimator for a model.
fn has_local_counter(resolved: &ResolvedModel, model: &str) -> bool {
    select_exact_source(&resolved.sources).is_some() || estimator(resolved, Some(model)).is_some()
}

fn select_exact_source(sources: &[LabelSource]) -> Option<ExactSource<'_>> {
    if let Some(counter) = TiktokenCounter::from_sources(sources) {
        return Some(ExactSource::Tiktoken(counter));
    }
    FilePin::from_sources(sources).map(ExactSource::File)
}

/// Counts a provider body, including its images, with the model it names.
pub async fn count_provider_request<B>(
    app: &App,
    provider: CountProvider,
    ProviderBody { body, raw, headers }: ProviderBody<B>,
    mode: Mode,
    mut permit: OwnedSemaphorePermit,
) -> Result<CountResult, ApiError>
where
    B: TryInto<ProviderRequest, Error = ProviderError>,
{
    #[derive(Deserialize)]
    struct Named {
        model: String,
    }

    // The provider can count content that a local counter must reject, so it comes first.
    let Named { model } = serde_json::from_slice(&raw).map_err(|_| ApiError::Internal)?;
    let resolved = app.resolve(Selector::Model(&model), mode).await?;
    if resolved.api.is_some_and(|api| api.provider == provider) {
        permit = match ApiCounter::resolve(app, &resolved, &model, mode, permit) {
            Ok(counter) => return counter.count_body(&raw, headers).await,
            Err(permit) => permit,
        };
    }
    let request = body.try_into().map_err(|err| match err {
        ProviderError::Unsupported { .. } => ApiError::UnsupportedContent(err.to_string().into()),
        _ => ApiError::Internal,
    })?;
    let selector = Selector::Model(request.model());
    let (tokenizer, counter) = resolve_counter(&resolved, &app.hf_cache, selector, mode).await?;
    let images = image_tokens(&request, resolved.spec.image())?;
    let mut result = run_count(tokenizer, counter, request, permit).await?;
    result.count += images;
    Ok(result)
}

fn image_tokens(request: &ProviderRequest, image: Option<&str>) -> Result<usize, ApiError> {
    let mut images = Vec::new();
    request.visit(&mut |item| {
        if let Item::Part(ContentPart::Image(image)) = item {
            images.push(image);
        }
    });
    if images.is_empty() {
        return Ok(0);
    }
    let counter = image
        .and_then(|name| ImageCounter::from_name(name).ok())
        .ok_or_else(|| {
            ApiError::UnsupportedContent("images cannot be counted for this model".into())
        })?;
    Ok(images.into_iter().map(|image| counter.count(image)).sum())
}

pub async fn run_count<I>(
    tokenizer: String,
    counter: Counter,
    input: I,
    permit: OwnedSemaphorePermit,
) -> Result<CountResult, ApiError>
where
    I: Request + Send + 'static,
{
    let mode = counter.resolved_mode();
    let engine = counter.engine();

    if matches!(counter, Counter::Estimate(_)) && text_bytes(&input) <= INLINE_ESTIMATE_BYTES {
        let count = counter.count(&input)?;
        drop(permit);
        return Ok(CountResult {
            tokenizer,
            mode,
            engine,
            count,
        });
    }

    let count = spawn_blocking(move || {
        let _permit = permit;
        counter.count(&input)
    })
    .await
    .map_err(|_| ApiError::Internal)??;

    Ok(CountResult {
        tokenizer,
        mode,
        engine,
        count,
    })
}

fn text_bytes(input: &impl Request) -> usize {
    let mut bytes = 0;
    Flattened(input).texts(&mut |text| bytes += text.len());
    bytes
}
