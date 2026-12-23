//! Bind a validated catalog once. Handles clone only the selected immutable
//! fit and parameters, never a global registry or an index into a later one.
use crate::{
    AudioFormula, EstimatorId, ImageFormula, LinearV1Weights, Model, ModelId, RawFrame,
    RequestModel, SingleUserEstimator, Spec, TargetFrame, TokenizerFamily, TrainedFrame,
};
use std::{collections::BTreeMap, sync::Arc};
use stopdividingbyfour_registry::snapshot::{Assignment, Catalog, Rules, Snapshot, Training};
pub use stopdividingbyfour_registry::snapshot::{CountProvider, MatchReason, Provider, MAX_BYTES};

#[derive(Debug)]
struct RawFit {
    id: String,
    weights: LinearV1Weights,
}

#[derive(Debug)]
struct RequestFit {
    model: String,
    source_sha256: String,
    trained: TrainedFrame,
    weights: LinearV1Weights,
}

#[derive(Debug)]
pub struct BoundSnapshot {
    version: u32,
    text: Rules<Binding>,
    images: Rules<ImageFormula>,
    audio: Rules<AudioFormula>,
}

#[derive(Clone, Debug)]
enum Estimate {
    Unsupported,
    Disabled,
    Raw(Arc<RawFit>),
    Substitute(crate::TextTokenizer),
    Request(Arc<RequestFit>, TargetFrame, TokenizerFamily),
}

#[derive(Clone, Debug)]
pub(crate) struct Binding {
    pub version: u32,
    tokenizer: Option<String>,
    estimate: Estimate,
    reason: Option<MatchReason>,
    pub provider: Option<Provider>,
    pub raw_frame: Option<RawFrame>,
    pub image: Option<ImageFormula>,
    pub audio: Option<AudioFormula>,
}

impl BoundSnapshot {
    pub fn from_json(json: &str) -> Result<Self, String> {
        let wire = Snapshot::decode(json)?;
        Self::bind(wire.validate()?)
    }

    fn bind(catalog: Catalog) -> Result<Self, String> {
        let mut raw = BTreeMap::new();
        let mut requests = BTreeMap::new();
        for (id, fit) in catalog.fits {
            if fit.contract != LinearV1Weights::CONTRACT {
                return Err(format!("unsupported inference contract {:?}", fit.contract));
            }
            let weights = LinearV1Weights::new(fit.bits.map(f32::from_bits))
                .ok_or_else(|| format!("nonfinite coefficients for {id:?}"))?;
            match fit.training {
                Training::RawText { .. } => {
                    raw.insert(id.clone(), Arc::new(RawFit { id, weights }));
                }
                Training::SingleUserRequest { model, trained } => {
                    requests.insert(
                        id,
                        Arc::new(RequestFit {
                            model,
                            source_sha256: fit.source_sha256,
                            trained,
                            weights,
                        }),
                    );
                }
            }
        }
        let text = catalog.text.map(|selection| {
            let estimate = match &selection.tokenizer.assignment {
                Assignment::RawText { fit, .. } => Estimate::Raw(raw[fit].clone()),
                Assignment::SingleUserRequest { fit } => Estimate::Request(
                    requests[fit].clone(),
                    selection.rule.framing.expect("validated request target"),
                    selection.tokenizer.family,
                ),
                Assignment::Disabled => Estimate::Disabled,
                Assignment::Unsupported => Estimate::Unsupported,
            };
            let rule = selection.rule;
            let raw_frame = rule.raw_frame.or_else(|| match rule.provider {
                Some(Provider {
                    provider: CountProvider::OpenAi,
                    single_message_overhead,
                }) => single_message_overhead.map(RawFrame::OpenAi),
                // Old snapshots omitted Mistral. Never inherit by prefix or across tokenizers.
                None if catalog.legacy_requests && !rule.prefix => {
                    match crate::RequestFrame::bundled(&rule.id) {
                        Some((name, frame @ RawFrame::Mistral(_)))
                            if selection.tokenizer.id == name =>
                        {
                            Some(frame)
                        }
                        _ => None,
                    }
                }
                _ => None,
            });
            Binding {
                raw_frame,
                version: catalog.version,
                estimate,
                tokenizer: Some(selection.tokenizer.id.clone()),
                reason: Some(rule.reason),
                provider: rule.provider,
                image: None,
                audio: None,
            }
        });
        Ok(Self {
            version: catalog.version,
            text,
            images: catalog.images,
            audio: catalog.audio,
        })
    }

    pub fn version(&self) -> u32 {
        self.version
    }

    pub fn ids(&self) -> impl Iterator<Item = &str> {
        self.text
            .ids()
            .chain(self.images.ids())
            .chain(self.audio.ids())
            .collect::<std::collections::BTreeSet<_>>()
            .into_iter()
    }

    pub fn model(&self, id: &str) -> Option<Model> {
        ModelId::new(id)?;
        let text = self.text.lookup(id);
        let image = self.images.lookup(id).copied();
        let audio = self.audio.lookup(id).copied();
        if text.is_none() && image.is_none() && audio.is_none() {
            return None;
        }
        let mut binding = text.cloned().unwrap_or(Binding {
            version: self.version,
            estimate: Estimate::Unsupported,
            tokenizer: None,
            reason: None,
            provider: None,
            raw_frame: None,
            image: None,
            audio: None,
        });
        binding.image = image;
        binding.audio = audio;
        Some(Model::from_binding(id, binding))
    }
}

impl Binding {
    pub(crate) fn disabled(&self) -> bool {
        matches!(self.estimate, Estimate::Disabled)
    }

    /// Request fits cannot score independent raw texts. Explicit exclusions
    /// also prohibit substitutes, while a missing assignment permits one.
    pub(crate) fn substitute(&self) -> Option<crate::TextTokenizer> {
        match self.estimate {
            Estimate::Unsupported | Estimate::Request(..) => {
                crate::fallback_text_estimator(self.tokenizer.as_deref())
                    .map(|(weights, _)| weights)
            }
            Estimate::Disabled | Estimate::Raw(_) | Estimate::Substitute(_) => None,
        }
    }

    pub fn request<'a>(&'a self, id: &'a str) -> Option<RequestModel<'a>> {
        let Estimate::Request(fit, frame, family) = &self.estimate else {
            return None;
        };
        Some(RequestModel {
            id: ModelId::new(id)?,
            framing: frame,
            estimator: SingleUserEstimator {
                id: ModelId::new(&fit.model)?,
                family: *family,
                weights: fit.weights,
                trained: fit.trained,
                source_sha256: &fit.source_sha256,
            },
        })
    }

    pub fn raw(&self) -> Option<Spec<'_>> {
        match &self.estimate {
            Estimate::Raw(fit) => Some(Spec {
                id: EstimatorId::new(&fit.id)?,
                weights: fit.weights,
            }),
            Estimate::Substitute(tokenizer) => Some(*tokenizer.model),
            _ => None,
        }
    }
}

impl Model {
    /// Fill an unsupported text assignment for a provider request while keeping
    /// the snapshot's media formulas and explicit exclusions.
    #[doc(hidden)]
    #[must_use]
    pub fn with_substitute_text(mut self) -> Self {
        let Some(binding) = &mut self.binding else {
            return self;
        };
        if matches!(binding.estimate, Estimate::Unsupported) {
            if let Some(weights) = binding.substitute() {
                binding.estimate = Estimate::Substitute(weights);
            }
        }
        self
    }

    /// Data revision for a downloaded model, or None for the SDK tables.
    pub fn registry_version(&self) -> Option<u32> {
        self.binding.as_ref().map(|b| b.version)
    }

    pub fn tokenizer_id(&self) -> Option<&str> {
        self.binding
            .as_ref()
            .and_then(|b| b.tokenizer.as_deref())
            .or_else(|| self.text().map(|t| t.name()))
    }

    /// A deliberate exclusion is distinct from an absent implementation.
    pub fn estimation_disabled(&self) -> bool {
        self.text_disabled
    }

    /// Descriptive only. No endpoint, credential or download policy is inferred.
    pub fn provider(&self) -> Option<Provider> {
        self.binding.as_ref()?.provider
    }

    /// Evidence for the selected tokenizer.
    pub fn match_reason(&self) -> Option<MatchReason> {
        self.binding.as_ref()?.reason
    }
}
