//! Model lookup shared by the trainer and the counting server.
use crate::{hf, hub::HuggingFace, Error};
use stopdividingbyfour_registry::{
    sources::MatchReason, CountApi, CountProvider, EstimatorPolicy, Framing, LabelSource,
    ModelCatalog, ModelId, ModelRegistry, ModelSpec, Scope, TokenizerFamily,
};

/// Query pinned and provider sources first, then public Hub repositories.
/// Callers can prepend custom lookups with `custom.or(resolver(catalog))`.
pub fn resolver(catalog: &ModelCatalog) -> impl ModelRegistry<ResolvedModel, Error> + '_ {
    Local(catalog).or(HuggingFace(catalog))
}

/// Common result for local registries, caller-supplied layers and Hub lookups.
#[derive(Clone)]
pub struct ResolvedModel {
    pub spec: ModelSpec,
    /// The file is usable, but its metadata needs revalidation before estimating.
    pub(crate) pending: Option<crate::hub::Pending>,
    pub tokenizer: String,
    pub family: TokenizerFamily,
    pub estimator: Option<EstimatorPolicy>,
    pub reason: MatchReason,
    /// Partial evidence still identifies the family and its pins for inspection.
    pub(crate) complete: bool,
    pub sources: Vec<LabelSource>,
    pub message_provider: Option<CountProvider>,
    pub api: Option<CountApi>,
    /// Discovery has already parsed the requested file. Use it for exact counts.
    pub loaded: Option<hf::Tokenizer>,
    pub file_bytes: u32,
}

impl ResolvedModel {
    pub fn exact_sources(&self) -> &[LabelSource] {
        if self.complete {
            &self.sources
        } else {
            &[]
        }
    }

    /// A transient config failure still permits exact counts from the parsed file.
    pub fn verification_pending(&self) -> bool {
        self.pending.is_some()
    }
}

pub struct Local<'a>(pub &'a ModelCatalog);

impl Local<'_> {
    /// A raw alias has only the selected tokenizer's own capabilities. Request
    /// aliases inherit the base's estimator and default framing, but never its API.
    pub fn bind(&self, mut spec: ModelSpec) -> Option<ResolvedModel> {
        let (entry, sources) = if let Some(name) = spec.tokenizer() {
            let entry = self.0.get(name)?;
            if entry
                .estimator
                .as_ref()
                .is_some_and(|p| p.scope != Scope::RawText)
            {
                return None;
            }
            let sources = if spec.allows_exact() {
                entry.default_sources.to_vec()
            } else {
                Vec::new()
            };
            (entry, sources)
        } else {
            let base = self.0.resolve_text(ModelId::new(spec.base()?)?)?;
            if base.tokenizer.estimator.as_ref()?.scope != Scope::SingleUserRequest {
                return None;
            }
            if spec.framing().is_none() {
                spec = spec.with_framing(base.framing.unwrap_or(Framing::NONE))?;
            }
            (base.tokenizer, Vec::new())
        };
        let estimator = entry
            .estimator
            .clone()
            .filter(|p| spec.accepts_estimator(&p.id));
        let spec = spec.with_assignment(
            estimator
                .as_ref()
                .and_then(|p| stopdividingbyfour_registry::EstimatorId::new(&p.id)),
        );
        Some(ResolvedModel {
            spec,
            tokenizer: entry.id().to_string(),
            family: entry.family(),
            estimator,
            reason: MatchReason::Explicit,
            complete: entry.is_complete(),
            sources,
            message_provider: None,
            api: None,
            loaded: None,
            pending: None,
            file_bytes: 0,
        })
    }
}

impl ModelRegistry<ResolvedModel, Error> for Local<'_> {
    fn lookup(&self, id: &str) -> Result<Option<ResolvedModel>, Error> {
        Ok(ModelId::new(id)
            .and_then(|model| self.0.resolve_text(model))
            .map(|resolved| ResolvedModel {
                spec: resolved.spec(id),
                tokenizer: resolved.tokenizer.id().to_string(),
                family: resolved.tokenizer.family(),
                estimator: resolved.tokenizer.estimator.clone(),
                reason: resolved.reason,
                complete: resolved.tokenizer.is_complete(),
                sources: resolved.sources.to_vec(),
                message_provider: resolved.message_provider,
                api: resolved.api,
                loaded: None,
                pending: None,
                file_bytes: 0,
            }))
    }
}
