//! Generate the portable projection from the same assignments and checked
//! coefficients as the embedded tables. No paths or download URLs travel.
use super::*;
use crate::{
    media::catalog::{MediaCatalog, MediaKind},
    AudioCatalog, BuiltInEncoding, CountApi, ImageCatalog, LabelSource, ModelCatalog,
    ModelResolver, ResolvedText, Scope, Source,
};

impl Provider {
    fn from_catalog(api: CountApi) -> Option<Self> {
        let provider = match api.provider {
            crate::CountProvider::Anthropic => CountProvider::Anthropic,
            crate::CountProvider::OpenAi => CountProvider::OpenAi,
            // Schema 1 readers reject the entire snapshot on an unknown provider.
            crate::CountProvider::Gemini | crate::CountProvider::Mistral => return None,
        };
        Some(Self {
            provider,
            single_message_overhead: api.single_message_overhead.map(|value| {
                u16::try_from(value).expect("catalog validated the provider overhead")
            }),
        })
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
            Source::SentencePiece { .. } | Source::TokenizerJson { .. } => Training::RawText {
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

fn exact(resolved: &ResolvedText<'_>) -> Exact {
    let entry = resolved.tokenizer;
    if !entry.complete {
        return Exact::Unsupported;
    }
    if resolved.allows_exact() && BuiltInEncoding::from_name(entry.id().as_str()).is_some() {
        return Exact::BuiltIn {
            encoding: entry.id().to_string(),
        };
    }
    let source = resolved.sources.first().or_else(|| {
        entry
            .label_source
            .as_ref()
            .filter(|s| matches!(s, LabelSource::SentencePiece { .. }))
    });
    match source {
        Some(
            LabelSource::HuggingFace { sha256, .. }
            | LabelSource::TokenizerJson { sha256, .. }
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

fn media_records<M: MediaKind>(catalog: &MediaCatalog<M>) -> Vec<Media<M::Formula>>
where
    for<'a> M::Id<'a>: Eq + std::fmt::Display,
{
    catalog
        .entries()
        .map(|entry| {
            let spec = entry.id();
            Media {
                id: spec.to_string(),
                formula: entry.formula,
                models: catalog
                    .models()
                    .filter(|(_, id)| *id == spec)
                    .map(|(name, _)| name.into())
                    .collect(),
                prefixes: catalog
                    .prefixes()
                    .filter(|(_, id)| *id == spec)
                    .map(|(name, _)| name.into())
                    .collect(),
            }
        })
        .collect()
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
        let mut add_rule = |id: &str, prefix, resolved: ResolvedText<'_>| {
            models.push(TextRule {
                id: id.into(),
                prefix,
                reason: resolved.reason,
                tokenizer: resolved.tokenizer.id().to_string(),
                exact: exact(&resolved),
                framing: resolved.framing.map(TargetFrame),
                raw_frame: resolved.raw_frame,
                provider: resolved.api.and_then(Provider::from_catalog),
            });
        };
        for (id, _) in catalog.models() {
            let resolved = catalog.resolve_text(ModelId::new(id).unwrap()).unwrap();
            add_rule(id, false, resolved);
        }
        for (prefix, _) in catalog.prefixes() {
            add_rule(prefix, true, catalog.resolve_prefix(prefix).unwrap());
        }
        let snapshot = Self {
            schema_major: SCHEMA_MAJOR,
            version: 1,
            request_rule: REQUEST_RULE.into(),
            media_rule: MEDIA_RULE.into(),
            fits,
            tokenizers,
            models,
            images: media_records(images),
            audio: media_records(audio),
        };
        let json = serde_json::to_string(&snapshot).unwrap();
        Self::decode(&json)
            .unwrap()
            .validate()
            .expect("valid bundled catalog");
        json
    }
}
