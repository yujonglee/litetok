pub mod api;
pub mod estimate;
pub mod hf;
pub mod tiktoken;

use axum::body::Bytes;
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use stopdividingbyfour::{
    fallback_text_estimator,
    providers::{
        media_tokens, ChatCompletions, Error as ProviderError, ProviderRequest, RequestBody,
    },
    Assignment, AudioCounter, Countable, Flattened, ImageCounter, ModelRegistry, ModelSpec,
    Request, RequestFrame, TextFallback,
};
use stopdividingbyfour_registry::{CountProvider, ModelId};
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

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, EnumString, IntoStaticStr)]
#[serde(rename_all = "lowercase")]
#[strum(serialize_all = "lowercase")]
pub enum Mode {
    #[default]
    Auto,
    Estimate,
    Exact,
}

impl<'de> Deserialize<'de> for Mode {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        String::deserialize(deserializer)?
            .parse()
            .map_err(serde::de::Error::custom)
    }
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
    pub fn count(&self, frame: RequestFrame, input: &impl Request) -> Result<usize, ApiError> {
        match self {
            Self::Estimate(counter) => counter.count(frame, input),
            Self::Tiktoken(counter) => Ok(counter.count(&frame.flatten(input))),
            Self::File(counter) => counter
                .count(&frame.flatten(input))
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

impl App {
    /// Only model selectors in estimate-capable modes may substitute. A
    /// failed lookup is distinct from a successful lookup with no counter.
    pub(crate) async fn select(
        &self,
        selector: Selector<'_>,
        mode: Mode,
    ) -> Result<Selection, ApiError> {
        let local = Local(&self.catalog);
        let id = match selector {
            Selector::Tokenizer(name) => {
                let spec = stopdividingbyfour::ModelSpec::text(name).ok_or(ApiError::Unknown)?;
                if self.catalog.get(name).is_none() {
                    return Err(ApiError::Unknown);
                }
                let model = local.bind(spec).ok_or(ApiError::Unsupported)?;
                return Ok(Selection::Strict(Arc::new(model)));
            }
            Selector::Model(id) => id,
        };
        ModelId::new(id).ok_or(ApiError::Unknown)?;
        if let Some(spec) = self
            .registry
            .lookup(id)
            .map_err(|_| ApiError::Unavailable)?
        {
            // Binding also marks unavailable engines as disabled. Capture
            // the registry's explicit veto before binding.
            let strict = mode == Mode::Exact || matches!(spec.assignment(), Assignment::Disabled);
            return match local.bind(spec.clone()) {
                Some(model) if strict => Ok(Selection::Strict(Arc::new(model))),
                Some(model) => Ok(Selection::Bound(Arc::new(model))),
                None if strict => Err(ApiError::Unsupported),
                None => Ok(Selection::Missing(
                    Box::new(spec),
                    TextFallback::NoEstimator,
                )),
            };
        }
        let resolved = match local.lookup(id).map_err(|_| ApiError::Internal)? {
            Some(model) => Ok(Arc::new(model)),
            None => self.hf_cache.resolve(&self.catalog, id, mode).await,
        };
        let mut selection = match resolved {
            Ok(model) if mode == Mode::Exact => Selection::Strict(model),
            Ok(model) => Selection::Bound(model),
            Err(ApiError::Unknown) if mode != Mode::Exact => {
                Selection::Missing(Box::default(), TextFallback::UnknownModel)
            }
            Err(error) => return Err(error),
        };
        selection.attach_media(id);
        Ok(selection)
    }
}

pub(crate) enum Selection {
    Strict(Arc<ResolvedModel>),
    Bound(Arc<ResolvedModel>),
    Missing(Box<ModelSpec>, TextFallback),
}

#[derive(PartialEq, Eq)]
pub(crate) enum TextInput {
    Raw,
    Conversation,
}

impl Selection {
    /// Local Gemini framing applies only when we estimate the conversation.
    pub(crate) fn uses_gemini_messages(&self, id: &str, mode: Mode) -> bool {
        match self {
            Self::Strict(_) | Self::Missing(_, TextFallback::NoEstimator) => false,
            Self::Missing(_, TextFallback::UnknownModel) => {
                CountProvider::default_message_provider(id) == Some(CountProvider::Gemini)
            }
            Self::Bound(model) => {
                model.message_provider == Some(CountProvider::Gemini)
                    && (mode == Mode::Estimate
                        || plan(model, Selector::Model(id), Mode::Exact).is_err())
            }
        }
    }

    // Attach media after Hub verification, without copying shared models
    // that have no bundled media rules.
    fn attach_media(&mut self, id: &str) {
        let image = ImageCounter::from_model(id).ok();
        let audio = AudioCounter::from_model(id).ok();
        if image.is_none() && audio.is_none() {
            return;
        }
        let spec = match self {
            Self::Bound(model) | Self::Strict(model) => &mut Arc::make_mut(model).spec,
            Self::Missing(spec, _) => spec.as_mut(),
        };
        if let Some(image) = image {
            *spec = std::mem::take(spec).with_image(image.id());
        }
        if let Some(audio) = audio {
            *spec = std::mem::take(spec).with_audio(audio.id());
        }
    }

    pub(crate) fn spec(&self) -> &ModelSpec {
        match self {
            Self::Bound(model) | Self::Strict(model) => &model.spec,
            Self::Missing(spec, _) => spec,
        }
    }

    pub(crate) async fn counter(
        &self,
        cache: &HfCache,
        selector: Selector<'_>,
        mode: Mode,
        input: TextInput,
    ) -> Result<(String, Counter, Option<TextFallback>), ApiError> {
        let (tokenizer, reason) = match self {
            Self::Bound(model) | Self::Strict(model) => {
                match resolve_counter(model, cache, selector, mode).await {
                    Ok((_, Counter::Estimate(EstimateCounter::Request(_))))
                        if input == TextInput::Raw => {}
                    Ok((id, counter)) => return Ok((id, counter, None)),
                    Err(ApiError::Unsupported) if matches!(self, Self::Bound(_)) => {}
                    Err(err) => return Err(err),
                }
                (Some(model.tokenizer.as_str()), TextFallback::NoEstimator)
            }
            Self::Missing(spec, reason) => (spec.tokenizer(), *reason),
        };
        let (weights, _) = fallback_text_estimator(tokenizer).ok_or(ApiError::Unsupported)?;
        Ok((
            weights.name().to_owned(),
            Counter::Estimate(EstimateCounter::Tokenizer(weights)),
            Some(reason),
        ))
    }
}

enum Plan<'a> {
    Ready(Counter),
    Load(FilePin<'a>),
}

fn plan<'a>(
    resolved: &'a ResolvedModel,
    selector: Selector<'_>,
    mode: Mode,
) -> Result<Plan<'a>, ApiError> {
    if mode == Mode::Estimate {
        if resolved.verification_pending() {
            return Err(ApiError::Unavailable);
        }
    } else {
        if let Some(tokenizer) = &resolved.loaded {
            let file = FileCounter::HuggingFace(tokenizer.clone());
            return Ok(Plan::Ready(Counter::File(file)));
        }
        let sources = resolved.exact_sources();
        if let Some(counter) = TiktokenCounter::from_sources(sources) {
            return Ok(Plan::Ready(Counter::Tiktoken(counter)));
        }
        if let Some(pin) = FilePin::from_sources(sources) {
            return Ok(Plan::Load(pin));
        }
        if mode == Mode::Exact {
            return Err(ApiError::Unsupported);
        }
    }

    let policy = resolved.estimator.as_ref().ok_or(ApiError::Unsupported)?;
    let model = match selector {
        Selector::Model(id) => Some((id, &resolved.spec)),
        Selector::Tokenizer(_) => None,
    };
    let counter = EstimateCounter::resolve(policy, model).ok_or(ApiError::Unsupported)?;
    Ok(Plan::Ready(Counter::Estimate(counter)))
}

/// A pinned file keeps the request local even if loading it later fails.
fn has_local_counter(resolved: &ResolvedModel, model: &str) -> bool {
    plan(resolved, Selector::Model(model), Mode::Auto).is_ok()
}

pub async fn resolve_counter(
    resolved: &ResolvedModel,
    hf_cache: &HfCache,
    selector: Selector<'_>,
    mode: Mode,
) -> Result<(String, Counter), ApiError> {
    let counter = match plan(resolved, selector, mode)? {
        Plan::Ready(counter) => counter,
        Plan::Load(pin) => hf_cache
            .load(pin)
            .await
            .map(Counter::File)
            .map_err(|error| {
                eprintln!("Failed to load {}: {error}", resolved.tokenizer);
                ApiError::Unavailable
            })?,
    };
    Ok((resolved.tokenizer.clone(), counter))
}

/// Chat Completions has no matching upstream count endpoint. The Responses
/// endpoint takes a different body, so even auto mode counts locally.
pub(crate) async fn count_chat_completions(
    app: &App,
    body: ChatCompletions,
    mode: Mode,
    permit: OwnedSemaphorePermit,
) -> Result<CountResult, ApiError> {
    let resolved = app.select(Selector::Model(body.model()), mode).await?;
    let request = body
        .into_request(RequestFrame::from_spec(resolved.spec()))
        .map_err(provider_error)?;
    count_local(app, request, &resolved, mode, permit).await
}

/// Counts a provider body, including its media, with the model it names.
pub async fn count_provider_request<B>(
    app: &App,
    providers: &[CountProvider],
    ProviderBody { body, raw, headers }: ProviderBody<B>,
    mode: Mode,
    permit: OwnedSemaphorePermit,
) -> Result<CountResult, ApiError>
where
    B: RequestBody,
{
    // The provider can count content that a local counter must reject, so it comes first.
    let model = body.model();
    let resolved = app.select(Selector::Model(model), mode).await?;
    if let Selection::Bound(bound) = &resolved {
        if let Some(counter) = ApiCounter::resolve(app, bound, model, mode).filter(|_| {
            bound
                .api
                .is_some_and(|api| providers.contains(&api.provider))
        }) {
            return counter.count_body(&raw, headers, permit).await;
        }
    }
    let request = body
        .into_request(RequestFrame::from_spec(resolved.spec()))
        .map_err(provider_error)?;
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
    resolved: &Selection,
    mode: Mode,
    permit: OwnedSemaphorePermit,
) -> Result<CountResult, ApiError> {
    let selector = Selector::Model(request.model());
    let (tokenizer, counter, _) = resolved
        .counter(&app.hf_cache, selector, mode, TextInput::Conversation)
        .await?;
    let media = media_tokens(&request, resolved.spec())
        .map_err(|reason| ApiError::UnsupportedContent(reason.into()))?;
    let frame = request.frame();
    let mut result = run_count(tokenizer, counter, frame, request, permit).await?;
    result.count = result.count.saturating_add(media);
    Ok(result)
}

pub async fn run_count<I>(
    tokenizer: String,
    counter: Counter,
    frame: RequestFrame,
    input: I,
    permit: OwnedSemaphorePermit,
) -> Result<CountResult, ApiError>
where
    I: Request + Send + 'static,
{
    let mode = counter.resolved_mode();
    let engine = counter.engine();

    if matches!(counter, Counter::Estimate(_)) && text_bytes(&input) <= INLINE_ESTIMATE_BYTES {
        let count = counter.count(frame, &input)?;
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
        counter.count(frame, &input)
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
    use stopdividingbyfour_registry::{
        snapshot::{Exact, Fit, Snapshot},
        AudioCatalog, ImageCatalog, ModelCatalog, Registry,
    };

    fn published_catalog(catalog: &ModelCatalog) -> Snapshot {
        // Exact capabilities depend on pins, so the projection only needs placeholder weights.
        let registry = Registry::read(Registry::bundled_dir()).unwrap();
        let fits = registry
            .entries()
            .iter()
            .map(|entry| {
                Fit::from_entry(
                    catalog,
                    entry,
                    stopdividingbyfour::LinearV1Weights::CONTRACT,
                    [0; stopdividingbyfour::FEATURE_COUNT],
                )
            })
            .collect();
        let images = ImageCatalog::read(ImageCatalog::bundled_dir()).unwrap();
        let audio = AudioCatalog::read(AudioCatalog::bundled_dir()).unwrap();
        Snapshot::decode(&Snapshot::bundled(catalog, fits, &images, &audio)).unwrap()
    }

    #[test]
    fn exact_plan_covers_the_bundled_catalog_except_unserved_sentencepiece() {
        let catalog = ModelCatalog::read(ModelCatalog::bundled_dir()).unwrap();
        let local = Local(&catalog);
        // Some families also have served JSON checkpoints. Exempt only the Hub .model IDs.
        let mut unserved = std::collections::BTreeSet::from([
            "AI-Sweden-Models/gpt-sw3-126m",
            "Gryphe/MythoMax-L2-13b",
            "baichuan-inc/Baichuan2-7B-Chat",
            "facebook/mbart-large-50-many-to-many-mmt",
            "google/mt5-small",
            "internlm/internlm2_5-7b-chat",
            "microsoft/deberta-v3-base",
        ]);
        for rule in published_catalog(&catalog).models {
            let model = if rule.prefix {
                format!("{}probe", rule.id)
            } else {
                rule.id
            };
            let advertised = rule.exact;
            let resolved = local.lookup(&model).unwrap().unwrap();
            assert_eq!(resolved.tokenizer, rule.tokenizer, "{model}");
            let label_only = unserved.remove(model.as_str())
                || matches!(resolved.tokenizer.as_str(), "gemma2-sp" | "gemma3-sp");
            let selected = plan(&resolved, Selector::Model(&model), Mode::Exact);
            if label_only {
                assert!(
                    matches!(advertised, Exact::Checkpoint { .. }),
                    "stale exception for {model}"
                );
                assert!(matches!(selected, Err(ApiError::Unsupported)), "{model}");
                continue;
            }
            match (&advertised, selected) {
                (Exact::Checkpoint { sha256 }, Ok(Plan::Load(pin))) => {
                    assert_eq!(pin.sha256, sha256, "{model}")
                }
                (
                    Exact::BuiltIn { .. } | Exact::ExternalEncoding { .. },
                    Ok(Plan::Ready(Counter::Tiktoken(_))),
                ) => {}
                (Exact::Unsupported, Err(ApiError::Unsupported)) => {
                    assert!(resolved.exact_sources().is_empty(), "{model}")
                }
                _ => panic!("exact selection for {model} disagrees with {advertised:?}"),
            }
        }
        assert!(unserved.is_empty(), "stale exceptions: {unserved:?}");
    }
}
