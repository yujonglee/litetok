pub mod api;
pub mod estimate;
pub mod hf;
pub mod tiktoken;

use axum::body::Bytes;
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use stopdividingbyfour::{
    providers::{Error as ProviderError, ProviderRequest},
    ContentPart, Countable, Flattened, Item, Model, Request,
};
use stopdividingbyfour_registry::{CountProvider, LabelSource, ModelCatalog, ModelId};
use strum::{EnumString, IntoStaticStr};
use tokio::{sync::OwnedSemaphorePermit, task::spawn_blocking};

use self::{
    api::ApiCounter,
    estimate::EstimateCounter,
    hf::{HfCache, HfCounter, HfPin},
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
    /// The provider's counting endpoint.
    Api,
}

pub enum Selector<'a> {
    Model(&'a str),
    Tokenizer(&'a str),
}

#[derive(Clone)]
pub enum Counter {
    Estimate(EstimateCounter),
    Tiktoken(TiktokenCounter),
    HuggingFace(HfCounter),
}

impl Counter {
    pub const fn engine(&self) -> EngineKind {
        match self {
            Self::Estimate(_) => EngineKind::Estimate,
            Self::Tiktoken(_) => EngineKind::Tiktoken,
            Self::HuggingFace(_) => EngineKind::HuggingFace,
        }
    }

    pub const fn resolved_mode(&self) -> ResolvedMode {
        match self {
            Self::Estimate(_) => ResolvedMode::Estimate,
            Self::Tiktoken(_) | Self::HuggingFace(_) => ResolvedMode::Exact,
        }
    }

    /// Text and framing tokens.
    pub fn count(&self, input: &impl Request) -> Result<usize, ApiError> {
        match self {
            Self::Estimate(counter) => counter.count(input),
            Self::Tiktoken(counter) => Ok(counter.count(&Flattened(input))),
            Self::HuggingFace(counter) => counter
                .count(&Flattened(input))
                .map_err(|_| ApiError::Internal),
        }
    }
}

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
    HuggingFace(HfPin<'a>),
}

pub async fn resolve_counter(
    catalog: &Arc<ModelCatalog>,
    hf_cache: &HfCache,
    selector: Selector<'_>,
    mode: Mode,
) -> Result<(String, Counter), ApiError> {
    let resolved;
    let (name, model, sources, policy) = match selector {
        Selector::Model(model) => {
            resolved = hf_cache.resolve(catalog, model).await?;
            if mode != Mode::Estimate {
                if let Some(tokenizer) = &resolved.loaded {
                    return Ok((
                        resolved.tokenizer.clone(),
                        Counter::HuggingFace(HfCounter(tokenizer.clone())),
                    ));
                }
            }
            (
                resolved.tokenizer.clone(),
                Some(model),
                resolved.sources.as_slice(),
                resolved.estimator.as_ref(),
            )
        }
        Selector::Tokenizer(name) => {
            let entry = catalog.get(name).ok_or(ApiError::Unknown)?;
            (
                name.to_owned(),
                None,
                entry.default_sources.as_ref(),
                entry.estimator.as_ref(),
            )
        }
    };
    let estimate = || EstimateCounter::resolve(policy?, model);

    if mode == Mode::Estimate {
        return estimate()
            .map(|counter| (name, Counter::Estimate(counter)))
            .ok_or(ApiError::Unsupported);
    }

    if let Some(source) = select_exact_source(&name, sources) {
        let counter = match source {
            ExactSource::Tiktoken(counter) => Counter::Tiktoken(counter),
            ExactSource::HuggingFace(pin) => hf_cache
                .load(pin)
                .await
                .map(Counter::HuggingFace)
                .map_err(|error| {
                    eprintln!("Failed to load {name}: {error}");
                    ApiError::Unavailable
                })?,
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
fn has_local_counter(catalog: &ModelCatalog, model: &str) -> bool {
    let Some(resolved) = ModelId::new(model).and_then(|id| catalog.resolve_text(id)) else {
        return false;
    };
    select_exact_source(resolved.tokenizer.id().as_str(), resolved.sources).is_some()
        || resolved
            .tokenizer
            .estimator
            .as_ref()
            .and_then(|policy| EstimateCounter::resolve(policy, Some(model)))
            .is_some()
}

fn select_exact_source<'a>(name: &str, sources: &'a [LabelSource]) -> Option<ExactSource<'a>> {
    if let Some(counter) = TiktokenCounter::from_sources(sources) {
        return Some(ExactSource::Tiktoken(counter));
    }
    HfPin::from_sources(sources)
        .map(ExactSource::HuggingFace)
        .or_else(|| TiktokenCounter::from_name(name).map(ExactSource::Tiktoken))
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
    if app.count_api_fallback {
        let Named { model } = serde_json::from_slice(&raw).map_err(|_| ApiError::Internal)?;
        if app
            .catalog
            .count_api(&model)
            .is_some_and(|api| api.provider == provider)
        {
            permit = match ApiCounter::resolve(app, &model, mode, permit) {
                Ok(counter) => return counter.count_body(&raw, headers).await,
                Err(permit) => permit,
            };
        }
    }
    let request = body.try_into().map_err(|err| match err {
        ProviderError::Unsupported { .. } => ApiError::UnsupportedContent(err.to_string().into()),
        _ => ApiError::Internal,
    })?;
    let selector = Selector::Model(request.model());
    let (tokenizer, counter) = resolve_counter(&app.catalog, &app.hf_cache, selector, mode).await?;
    let images = image_tokens(&request)?;
    let mut result = run_count(tokenizer, counter, request, permit).await?;
    result.count += images;
    Ok(result)
}

fn image_tokens(request: &ProviderRequest) -> Result<usize, ApiError> {
    let mut images = Vec::new();
    request.visit(&mut |item| {
        if let Item::Part(ContentPart::Image(image)) = item {
            images.push(image);
        }
    });
    if images.is_empty() {
        return Ok(0);
    }
    Model::from_id(request.model())
        .and_then(|model| {
            images
                .into_iter()
                .map(|image| model.count_image(image))
                .sum()
        })
        .map_err(|_| ApiError::UnsupportedContent("images cannot be counted for this model".into()))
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
