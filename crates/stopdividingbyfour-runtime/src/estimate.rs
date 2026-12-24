use alloc::string::ToString;

use crate::{
    binding, model, BundledCatalog, Error, ModelId, ModelResolver, Text, TextTokenizer, TokenizerId,
};

/// Why an estimate used substitute weights.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TextFallback {
    /// The text catalog recognizes the model but this build lacks its raw-text estimator.
    NoEstimator,
    /// The text catalog has no mapping for the model.
    UnknownModel,
}

impl TextFallback {
    /// Stable value used by the language bindings and HTTP API.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::NoEstimator => "no_estimator",
            Self::UnknownModel => "unknown_model",
        }
    }
}

/// A raw-text estimate and the weights used to compute it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TextEstimate {
    /// Estimated tokens, excluding message framing.
    pub count: usize,
    /// ID of the estimator actually used.
    pub estimator: &'static str,
    /// None when the model has an assigned raw-text estimator.
    pub fallback: Option<TextFallback>,
}

// Include the rules omitted from strict lookup, preserving exact and longest-prefix precedence.
struct EstimateCatalog;

impl ModelResolver<Text> for EstimateCatalog {
    fn exact(&self, model: &str) -> Option<TokenizerId<'_>> {
        ModelResolver::<Text>::exact(&BundledCatalog, model).or_else(|| {
            let i = model::MISSING_MODELS
                .binary_search_by_key(&model, |&(name, _)| name)
                .ok()?;
            TokenizerId::new(model::MISSING_MODELS[i].1)
        })
    }

    fn prefixes(&self) -> impl Iterator<Item = (&str, TokenizerId<'_>)> {
        ModelResolver::<Text>::prefixes(&BundledCatalog).chain(
            model::MISSING_PREFIXES
                .iter()
                .map(|&(prefix, id)| (prefix, TokenizerId::new(id).unwrap())),
        )
    }
}

/// Choose substitute weights for a resolved tokenizer ID, or pass None for an unknown model.
/// Returns None when the build contains no raw-text estimators.
pub fn fallback_text_estimator(tokenizer: Option<&str>) -> Option<(TextTokenizer, TextFallback)> {
    let (index, reason) = fallback_index(tokenizer)?;
    Some((TextTokenizer::by_index(index)?, reason))
}

// Ordered by preference. A missing source applies to every tokenizer.
// On the validation corpus Llama 3 has less aggregate bias on Qwen3.
// o200k_base has the lowest mean percentage error across the catalog.
const SUBSTITUTES: &[(Option<&str>, &str)] = &[(Some("qwen3"), "llama3"), (None, "o200k_base")];

fn fallback_index(tokenizer: Option<&str>) -> Option<(usize, TextFallback)> {
    let substitute = SUBSTITUTES
        .iter()
        .filter(|(source, _)| source.is_none() || *source == tokenizer)
        .find_map(|(_, target)| TextTokenizer::index_of(target))
        .or_else(|| TextTokenizer::all().next().map(|_| 0))?;
    let reason = if tokenizer.is_some() {
        TextFallback::NoEstimator
    } else {
        TextFallback::UnknownModel
    };
    Some((substitute, reason))
}

/// Allocation-free estimator selection for hosts that pass text separately from model IDs.
pub fn text_estimator_index(model: ModelId<'_>) -> Option<(usize, Option<TextFallback>)> {
    let id = EstimateCatalog.resolve(model);
    if let Some(index) = id.and_then(|id| TextTokenizer::index_of(id.as_str())) {
        return Some((index, None));
    }
    let (index, reason) = fallback_index(id.map(|id| id.as_str()))?;
    Some((index, Some(reason)))
}

/// Estimate raw text for a model, using substitute weights when needed.
/// Invalid model IDs, oversized input and builds without raw-text weights return errors.
///
/// This function uses only the release's bundled data and ignores fetched registries and
/// custom models. `Estimator::count_estimate` in the providers crate uses the selected catalog
/// and custom models and returns an error when no weights are assigned.
pub fn estimate_text(model: &str, text: impl AsRef<[u8]>) -> binding::Result<TextEstimate> {
    let (tokenizer, fallback) = text_estimator(model)?;
    Ok(TextEstimate {
        count: tokenizer.try_count_estimate_bytes(text.as_ref())?,
        estimator: tokenizer.estimator().as_str(),
        fallback,
    })
}

/// Select the same bundled raw-text weights as [`estimate_text`] once for a sequence of texts.
pub fn text_estimator(model: &str) -> crate::Result<(TextTokenizer, Option<TextFallback>)> {
    let id = ModelId::new(model).ok_or_else(|| Error::UnknownModel {
        name: model.to_string(),
    })?;
    let (index, fallback) = text_estimator_index(id).ok_or_else(|| Error::UnsupportedModality {
        model: model.to_string(),
        modality: crate::Modality::Text,
    })?;
    Ok((model::TOKENIZERS[index], fallback))
}

/// Select raw weights from a resolved catalog assignment without looking up the
/// model ID again. A request fit cannot estimate unframed text.
pub fn text_estimator_for_spec(
    spec: &crate::ModelSpec,
) -> Option<(TextTokenizer, Option<TextFallback>)> {
    if matches!(spec.assignment(), crate::Assignment::Disabled) {
        return None;
    }
    if let Some(name) = spec.tokenizer() {
        let weights = match spec.estimator() {
            Some(id) => crate::EstimatorId::new(id).and_then(TextTokenizer::from_estimator_id),
            None => TextTokenizer::from_name(name)
                .ok()
                .filter(|t| spec.accepts_estimator(t.estimator().as_str())),
        };
        if let Some(weights) = weights {
            return Some((weights, None));
        }
    }
    let (weights, reason) = fallback_text_estimator(Some(spec.tokenizer().unwrap_or_default()))?;
    Some((weights, Some(reason)))
}
