//! Generate the portable projection from the same assignments and checked
//! coefficients as the embedded tables. No paths or download URLs travel.
use super::*;
use crate::{
    AudioCatalog, CountApi, ImageCatalog, LabelSource, ModelCatalog, ModelResolver, Scope, Source,
};

impl From<CountApi> for Provider {
    fn from(api: CountApi) -> Self {
        Self {
            provider: match api.provider {
                crate::CountProvider::Anthropic => CountProvider::Anthropic,
                crate::CountProvider::OpenAi => CountProvider::OpenAi,
            },
            single_message_overhead: api
                .single_message_overhead
                .map(|value| value.try_into().unwrap()),
        }
    }
}

impl Fit {
    pub fn from_entry(
        catalog: &ModelCatalog,
        entry: &crate::Entry,
        contract: &str,
        bits: [u32; 23],
    ) -> Self {
        let training = match &entry.source {
            Source::RawTextCounts { model, .. } => Training::RawText {
                source: model.clone(),
                // source_sha256 pins the label file. No cross-tokenizer reuse.
                counts_sha256: None,
            },
            Source::SingleUserCounts { trained, .. } => Training::SingleUserRequest {
                model: entry.request_model().unwrap().to_string(),
                trained: *trained,
            },
            Source::Tiktoken { encoding, .. } => Training::RawText {
                source: encoding.clone(),
                counts_sha256: catalog.raw_counts_digest(entry.id().as_str()),
            },
            Source::SentencePiece { .. } => Training::RawText {
                source: entry.id().to_string(),
                counts_sha256: catalog.raw_counts_digest(entry.id().as_str()),
            },
            Source::HuggingFace { repo, .. } => Training::RawText {
                source: repo.clone(),
                counts_sha256: catalog.raw_counts_digest(entry.id().as_str()),
            },
        };
        Self {
            id: entry.id().to_string(),
            contract: contract.into(),
            source_sha256: entry.source.sha256().into(),
            training,
            bits,
            coefficients_sha256: Fit::digest(&bits),
        }
    }
}

fn exact(entry: &crate::CatalogEntry, sources: &[LabelSource], builtin: bool) -> Exact {
    if !entry.complete {
        return Exact::Unsupported;
    }
    if builtin {
        return Exact::BuiltIn {
            encoding: entry.id().to_string(),
        };
    }
    let source = sources.first().or_else(|| {
        entry
            .label_source
            .as_ref()
            .filter(|s| matches!(s, LabelSource::SentencePiece { .. }))
    });
    match source {
        Some(
            LabelSource::HuggingFace { sha256, .. }
            | LabelSource::Tekken { sha256, .. }
            | LabelSource::SentencePiece { sha256, .. },
        ) => Exact::Checkpoint {
            sha256: sha256.clone(),
        },
        Some(LabelSource::Tiktoken { encoding }) => Exact::ExternalEncoding {
            encoding: encoding.clone(),
        },
        Some(LabelSource::RawTextCounts { .. }) | None => Exact::Unsupported,
    }
}

impl crate::ResolvedText<'_> {
    /// The exact capability published for this binding, independent of server policy.
    pub fn published_exact(&self) -> Exact {
        exact(self.tokenizer, self.sources, self.allows_exact())
    }
}

impl Snapshot {
    pub fn bundled(
        catalog: &ModelCatalog,
        fits: Vec<Fit>,
        images: &ImageCatalog,
        audio: &AudioCatalog,
    ) -> String {
        let tokenizers = catalog
            .entries()
            .map(|entry| {
                let assignment = match &entry.estimator {
                    Some(policy) if policy.scope == Scope::RawText => Assignment::RawText {
                        fit: policy.id.clone(),
                        // validate_estimators has compared every applicable file
                        // fingerprint with this corpus before publication.
                        matching_raw_counts: if entry.id().as_str() == policy.id {
                            None
                        } else {
                            catalog.raw_counts_digest(&policy.id)
                        },
                    },
                    Some(policy) => Assignment::SingleUserRequest {
                        fit: policy.id.clone(),
                    },
                    None => Assignment::Unsupported,
                };
                Tokenizer {
                    id: entry.id().to_string(),
                    family: entry.family(),
                    assignment,
                }
            })
            .collect();
        let mut models = Vec::new();
        for (id, _) in catalog.models() {
            let resolved = catalog.resolve_text(ModelId::new(id).unwrap()).unwrap();
            models.push(TextRule {
                id: id.into(),
                prefix: false,
                reason: resolved.reason,
                tokenizer: resolved.tokenizer.id().to_string(),
                exact: resolved.published_exact(),
                framing: resolved.framing.map(TargetFrame),
                provider: resolved.api.map(Provider::from),
            });
        }
        for (prefix, id) in catalog.prefixes() {
            let tokenizer = catalog.get(id.as_str()).unwrap();
            models.push(TextRule {
                id: prefix.into(),
                prefix: true,
                reason: catalog.prefix_reason(prefix),
                tokenizer: id.to_string(),
                exact: exact(
                    tokenizer,
                    catalog.prefix_sources(prefix),
                    catalog.prefix_allows_exact(prefix),
                ),
                framing: None,
                provider: None,
            });
        }
        let images = images
            .entries()
            .map(|entry| Media {
                id: entry.id().to_string(),
                formula: entry.formula,
                models: images
                    .models()
                    .filter(|(_, id)| *id == entry.id())
                    .map(|(name, _)| name.into())
                    .collect(),
                prefixes: images
                    .prefixes()
                    .filter(|(_, id)| *id == entry.id())
                    .map(|(name, _)| name.into())
                    .collect(),
            })
            .collect();
        let audio = audio
            .entries()
            .map(|entry| Media {
                id: entry.id().to_string(),
                formula: entry.formula,
                models: audio
                    .models()
                    .filter(|(_, id)| *id == entry.id())
                    .map(|(name, _)| name.into())
                    .collect(),
                prefixes: audio
                    .prefixes()
                    .filter(|(_, id)| *id == entry.id())
                    .map(|(name, _)| name.into())
                    .collect(),
            })
            .collect();
        let snapshot = Self {
            schema_major: SCHEMA_MAJOR,
            version: 1,
            request_rule: "provider-events-v1".into(),
            media_rule: MEDIA_RULE.into(),
            fits,
            tokenizers,
            models,
            images,
            audio,
        };
        let json = serde_json::to_string(&snapshot).unwrap();
        Self::decode(&json)
            .unwrap()
            .validate()
            .expect("valid bundled catalog");
        json
    }
}
