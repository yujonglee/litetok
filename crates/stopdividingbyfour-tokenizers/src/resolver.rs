//! Model lookup shared by the trainer and the counting server.
use crate::{hf, hub::HuggingFace, Error};
use stopdividingbyfour_registry::{
    sources::MatchReason, CountApi, EstimatorPolicy, Framing, LabelSource, ModelCatalog, ModelId,
    ModelRegistry, TokenizerFamily,
};

/// Query pinned and provider sources first, then public Hub repositories.
/// Callers can prepend custom lookups with `custom.or(resolver(catalog))`.
pub fn resolver(catalog: &ModelCatalog) -> impl ModelRegistry<ResolvedModel, Error> + '_ {
    Local(catalog).or(HuggingFace(catalog))
}

/// Common result for local registries, caller-supplied layers and Hub lookups.
#[derive(Clone)]
pub struct ResolvedModel {
    pub tokenizer: String,
    pub family: TokenizerFamily,
    pub estimator: Option<EstimatorPolicy>,
    pub reason: MatchReason,
    pub sources: Vec<LabelSource>,
    pub framing: Option<Framing>,
    pub api: Option<CountApi>,
    /// Discovery has already parsed the requested file. Use it for exact counts.
    pub loaded: Option<hf::Tokenizer>,
    pub file_bytes: u32,
}

pub struct Local<'a>(pub &'a ModelCatalog);

impl ModelRegistry<ResolvedModel, Error> for Local<'_> {
    fn lookup(&self, id: &str) -> Result<Option<ResolvedModel>, Error> {
        Ok(ModelId::new(id)
            .and_then(|model| self.0.resolve_text(model))
            .map(|resolved| ResolvedModel {
                tokenizer: resolved.tokenizer.id().to_string(),
                family: resolved.tokenizer.family(),
                estimator: resolved.tokenizer.estimator.clone(),
                reason: resolved.reason,
                sources: resolved.sources.to_vec(),
                framing: resolved.framing,
                api: resolved.api,
                loaded: None,
                file_bytes: 0,
            }))
    }
}
