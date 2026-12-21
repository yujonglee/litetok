use std::str::FromStr;

use serde::{Deserialize, Serialize};
use stopdividingbyfour::{request_estimator, Countable, SingleUserEstimator, Tokenizer};
use stopdividingbyfour_registry::{LabelSource, ModelCatalog, ModelId};
use stopdividingbyfour_tokenizers::{raw_options, tiktoken, CoreBPE};
use tokio::{sync::OwnedSemaphorePermit, task::spawn_blocking};

use crate::{cache::TokenizerCache, error::ApiError};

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
    Estimate(Tokenizer),
    RequestEstimate(&'static SingleUserEstimator<'static>),
    Tiktoken(&'static CoreBPE),
    HuggingFace(tokenizers::Tokenizer),
}

impl Counter {
    pub const fn engine(&self) -> EngineKind {
        match self {
            Self::Estimate(_) | Self::RequestEstimate(_) => EngineKind::Estimate,
            Self::Tiktoken(_) => EngineKind::Tiktoken,
            Self::HuggingFace(_) => EngineKind::HuggingFace,
        }
    }

    pub const fn resolved_mode(&self) -> ResolvedMode {
        match self {
            Self::Estimate(_) | Self::RequestEstimate(_) => ResolvedMode::Estimate,
            Self::Tiktoken(_) | Self::HuggingFace(_) => ResolvedMode::Exact,
        }
    }

    pub fn count(&self, input: &(impl Countable + ?Sized)) -> Result<usize, tokenizers::Error> {
        match self {
            Self::Estimate(tokenizer) => Ok(tokenizer.count_estimate(input)),
            Self::RequestEstimate(estimator) => {
                let mut total = 0usize;
                input.texts(&mut |text| {
                    if let Some(tokens) = estimator.estimate(text) {
                        total += tokens;
                    }
                });
                Ok(total)
            }
            Self::Tiktoken(bpe) => {
                let mut total = input.overhead();
                input.texts(&mut |text| {
                    total += bpe.encode_ordinary(text).len();
                });
                Ok(total)
            }
            Self::HuggingFace(tokenizer) => {
                let options = raw_options();
                let mut tokens = Vec::new();
                let mut total = input.overhead();
                let mut error = None;
                input.texts(&mut |text| {
                    if error.is_some() {
                        return;
                    }
                    tokens.clear();
                    match tokenizer.encode_into(text, &options, &mut tokens) {
                        Ok(()) => total += tokens.len(),
                        Err(err) => error = Some(err),
                    }
                });
                if let Some(err) = error {
                    return Err(err);
                }
                Ok(total)
            }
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
    Tiktoken(&'static CoreBPE),
    HuggingFace { sha256: &'a str, urls: Vec<String> },
}

pub async fn resolve_counter(
    catalog: &ModelCatalog,
    cache: &TokenizerCache,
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
        return estimate_counter(compiled, model).map(|counter| (name, counter));
    }

    if let Some(source) = select_exact_source(catalog, &name, entry, variant_sources) {
        let counter = match source {
            ExactSource::Tiktoken(bpe) => Counter::Tiktoken(bpe),
            ExactSource::HuggingFace { sha256, urls } => cache
                .get(sha256, urls)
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
        return estimate_counter(compiled, model).map(|counter| (name, counter));
    }

    Err(ApiError::Unsupported)
}

fn estimate_counter(compiled: Option<Tokenizer>, model: Option<&str>) -> Result<Counter, ApiError> {
    if let Some(tokenizer) = compiled {
        return Ok(Counter::Estimate(tokenizer));
    }
    if let Some(estimator) = model.and_then(request_estimator) {
        return Ok(Counter::RequestEstimate(estimator));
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
    if let Some(bpe) = tiktoken(name) {
        return Some(ExactSource::Tiktoken(bpe));
    }
    match entry?.label_source.as_ref()? {
        LabelSource::Tiktoken { encoding } => tiktoken(encoding).map(ExactSource::Tiktoken),
        LabelSource::HuggingFace { repo, .. } => exact_from_sources(catalog.checkpoints(repo)),
        LabelSource::SentencePiece { .. } => None,
    }
}

fn exact_from_sources(sources: &[LabelSource]) -> Option<ExactSource<'_>> {
    if let Some(bpe) = sources.iter().find_map(|source| match source {
        LabelSource::Tiktoken { encoding } => tiktoken(encoding),
        _ => None,
    }) {
        return Some(ExactSource::Tiktoken(bpe));
    }

    let LabelSource::HuggingFace { file, sha256, .. } = sources.first()? else {
        return None;
    };
    // Mistral's tekken.json uses a different schema from Hugging Face tokenizer.json.
    if !file.ends_with(".json") || file.rsplit('/').next() == Some("tekken.json") {
        return None;
    }
    let urls = sources
        .iter()
        .filter_map(|source| match source {
            LabelSource::HuggingFace {
                repo,
                revision,
                file,
                ..
            } => Some(format!(
                "https://huggingface.co/{repo}/resolve/{revision}/{file}"
            )),
            _ => None,
        })
        .collect();
    Some(ExactSource::HuggingFace { sha256, urls })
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

    if matches!(counter, Counter::Estimate(_) | Counter::RequestEstimate(_))
        && text_bytes(&input) <= INLINE_ESTIMATE_BYTES
    {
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
