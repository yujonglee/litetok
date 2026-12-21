pub mod estimate;
pub mod hf;
pub mod tiktoken;

use std::str::FromStr;

use serde::{Deserialize, Serialize};
use stopdividingbyfour::{Countable, Tokenizer};
use stopdividingbyfour_registry::{LabelSource, ModelCatalog, ModelId};
use stopdividingbyfour_tokenizers::hf::Error as HfError;
use tokio::{sync::OwnedSemaphorePermit, task::spawn_blocking};

use self::{
    estimate::EstimateCounter,
    hf::{HfCache, HfCounter, HfPin},
    tiktoken::TiktokenCounter,
};
use crate::error::ApiError;

const INLINE_ESTIMATE_BYTES: usize = 64 * 1024;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Mode {
    #[default]
    Auto,
    Estimate,
    Exact,
}

impl FromStr for Mode {
    type Err = ();

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value {
            "auto" => Ok(Self::Auto),
            "estimate" => Ok(Self::Estimate),
            "exact" => Ok(Self::Exact),
            _ => Err(()),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum ResolvedMode {
    Estimate,
    Exact,
}

impl ResolvedMode {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Estimate => "estimate",
            Self::Exact => "exact",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum EngineKind {
    Estimate,
    Tiktoken,
    HuggingFace,
}

impl EngineKind {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Estimate => "estimate",
            Self::Tiktoken => "tiktoken",
            Self::HuggingFace => "huggingface",
        }
    }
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

    pub fn count(&self, input: &(impl Countable + ?Sized)) -> Result<usize, HfError> {
        match self {
            Self::Estimate(counter) => Ok(counter.count(input)),
            Self::Tiktoken(counter) => Ok(counter.count(input)),
            Self::HuggingFace(counter) => counter.count(input),
        }
    }
}

pub struct CountResult {
    pub tokenizer: String,
    pub mode: ResolvedMode,
    pub engine: EngineKind,
    pub count: usize,
}

enum ExactSource<'a> {
    Tiktoken(TiktokenCounter),
    HuggingFace(HfPin<'a>),
}

pub async fn resolve_counter(
    catalog: &ModelCatalog,
    hf_cache: &HfCache,
    selector: Selector<'_>,
    mode: Mode,
) -> Result<(String, Counter), ApiError> {
    let (name, model, variant_sources) = match selector {
        Selector::Model(model) => {
            let (id, sources) = ModelId::new(model)
                .and_then(|id| catalog.resolve_target(id))
                .ok_or(ApiError::Unknown)?;
            (id.to_string(), Some(model), sources)
        }
        Selector::Tokenizer(name) => (name.to_owned(), None, &[][..]),
    };

    let compiled = Tokenizer::from_name(&name).ok();
    let entry = catalog.get(&name);
    if compiled.is_none() && entry.is_none() {
        return Err(ApiError::Unknown);
    }

    if mode == Mode::Estimate {
        return EstimateCounter::resolve(compiled, model)
            .map(|counter| (name, Counter::Estimate(counter)))
            .ok_or(ApiError::Unsupported);
    }

    if let Some(source) = select_exact_source(catalog, &name, entry, variant_sources) {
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
        return EstimateCounter::resolve(compiled, model)
            .map(|counter| (name, Counter::Estimate(counter)))
            .ok_or(ApiError::Unsupported);
    }

    Err(ApiError::Unsupported)
}

fn select_exact_source<'a>(
    catalog: &'a ModelCatalog,
    name: &str,
    entry: Option<&'a stopdividingbyfour_registry::CatalogEntry>,
    variant_sources: &'a [LabelSource],
) -> Option<ExactSource<'a>> {
    if let Some(source) = exact_from_sources(variant_sources) {
        return Some(source);
    }
    if let Some(counter) = TiktokenCounter::from_name(name) {
        return Some(ExactSource::Tiktoken(counter));
    }
    match entry?.label_source.as_ref()? {
        LabelSource::Tiktoken { encoding } => {
            TiktokenCounter::from_name(encoding).map(ExactSource::Tiktoken)
        }
        LabelSource::HuggingFace { repo, .. } => exact_from_sources(catalog.checkpoints(repo)),
        LabelSource::SentencePiece { .. } => None,
    }
}

fn exact_from_sources(sources: &[LabelSource]) -> Option<ExactSource<'_>> {
    if let Some(counter) = TiktokenCounter::from_sources(sources) {
        return Some(ExactSource::Tiktoken(counter));
    }
    HfPin::from_sources(sources).map(ExactSource::HuggingFace)
}

pub async fn run_count<I>(
    tokenizer: String,
    counter: Counter,
    input: I,
    permit: OwnedSemaphorePermit,
) -> Result<CountResult, ApiError>
where
    I: Countable + Send + 'static,
{
    let mode = counter.resolved_mode();
    let engine = counter.engine();

    if matches!(counter, Counter::Estimate(_)) && text_bytes(&input) <= INLINE_ESTIMATE_BYTES {
        let count = counter.count(&input).map_err(|_| ApiError::Internal)?;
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
        counter.count(&input).map_err(|_| ApiError::Internal)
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

fn text_bytes(input: &impl Countable) -> usize {
    let mut bytes = 0;
    input.texts(&mut |text| bytes += text.len());
    bytes
}
