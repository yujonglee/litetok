pub mod api;
pub mod estimate;
pub mod hf;
pub mod tiktoken;

use axum::body::Bytes;
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use stopdividingbyfour::{
    providers::{ChatCompletions, Error as ProviderError, ProviderRequest},
    AudioCounter, ContentPart, Countable, Flattened, ImageCounter, Item, ModelRegistry, ModelSpec,
    Request,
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
        let resolved = match local.lookup(id).map_err(|_| ApiError::Internal)? {
            Some(model) => Arc::new(model),
            None => self.hf_cache.resolve(&self.catalog, id, mode).await?,
        };
        Ok(with_bundled_media(id, resolved))
    }
}

// Hub verification can replace the text spec. Attach media to the final selection
// and keep sharing the cached model when there are no bundled media rules.
fn with_bundled_media(id: &str, mut model: Arc<ResolvedModel>) -> Arc<ResolvedModel> {
    if let Ok(image) = ImageCounter::from_model(id) {
        let spec = &mut Arc::make_mut(&mut model).spec;
        *spec = std::mem::take(spec).with_image(image.id());
    }
    if let Ok(audio) = AudioCounter::from_model(id) {
        let spec = &mut Arc::make_mut(&mut model).spec;
        *spec = std::mem::take(spec).with_audio(audio.id());
    }
    model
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

/// Chat Completions has no matching upstream count endpoint. The Responses
/// endpoint takes a different body, so even auto mode counts locally.
pub(crate) async fn count_chat_completions(
    app: &App,
    body: ChatCompletions,
    mode: Mode,
    permit: OwnedSemaphorePermit,
) -> Result<CountResult, ApiError> {
    let request = ProviderRequest::try_from(body).map_err(provider_error)?;
    let resolved = app.resolve(Selector::Model(request.model()), mode).await?;
    count_local(app, request, &resolved, mode, permit).await
}

/// Counts a provider body, including its media, with the model it names.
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
    let request = body.try_into().map_err(provider_error)?;
    count_local(app, request, &resolved, mode, permit).await
}

fn provider_error(err: ProviderError) -> ApiError {
    match err {
        ProviderError::Unsupported { .. } => ApiError::UnsupportedContent(err.to_string().into()),
        _ => ApiError::Internal,
    }
}

async fn count_local(
    app: &App,
    request: ProviderRequest,
    resolved: &ResolvedModel,
    mode: Mode,
    permit: OwnedSemaphorePermit,
) -> Result<CountResult, ApiError> {
    let selector = Selector::Model(request.model());
    let (tokenizer, counter) = resolve_counter(resolved, &app.hf_cache, selector, mode).await?;
    let media = media_tokens(&request, &resolved.spec)?;
    let mut result = run_count(tokenizer, counter, request, permit).await?;
    result.count = result.count.saturating_add(media);
    Ok(result)
}

fn media_tokens(request: &impl Request, spec: &ModelSpec) -> Result<usize, ApiError> {
    let images = spec
        .image()
        .and_then(|name| ImageCounter::from_name(name).ok());
    let audio = spec
        .audio()
        .and_then(|name| AudioCounter::from_name(name).ok());
    let mut total = Ok(0usize);
    request.visit(&mut |item| {
        let Ok(count) = total else { return };
        let tokens = match item {
            Item::Part(ContentPart::Image(input)) => images
                .map(|counter| counter.count(input))
                .ok_or("images cannot be counted for this model"),
            Item::Part(ContentPart::Audio(input)) => audio
                .map(|counter| counter.count(input))
                .ok_or("audio cannot be counted for this model"),
            Item::Part(ContentPart::Video(_)) => Err("video cannot be counted for this model"),
            Item::Part(ContentPart::Text(_))
            | Item::System
            | Item::Message { .. }
            | Item::Tool(_)
            | Item::ToolChoice(_)
            | Item::ToolCall { .. } => return,
        };
        total = tokens.map(|n| count.saturating_add(n));
    });
    total.map_err(|message| ApiError::UnsupportedContent(message.into()))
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

#[cfg(test)]
mod tests {
    use super::*;
    use stopdividingbyfour::{Framing, VideoInput};

    #[test]
    fn video_rejects_the_entire_request() {
        struct WithVideo;
        impl Request for WithVideo {
            fn framing(&self) -> Framing {
                Framing::NONE
            }

            fn visit(&self, each: &mut dyn FnMut(Item<'_>)) {
                each(Item::Part(ContentPart::Video(VideoInput::from_secs(1))));
                each(Item::Part(ContentPart::Text("describe this clip")));
            }
        }
        assert!(matches!(
            media_tokens(&WithVideo, &ModelSpec::default()),
            Err(ApiError::UnsupportedContent(message)) if message.contains("video")
        ));
    }
}
