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
        // The weights can come from another tokenizer's labels. Name the one that was counted.
        let trained_on = catalog.trained_on(entry.id().as_str());
        let raw_text = |source: &str| Training::RawText {
            source: source.to_owned(),
            // For hosted counts, source_sha256 already pins the label file.
            counts_sha256: trained_on.and_then(|t| catalog.raw_counts_digest(t.id().as_str())),
        };
        let training = match &entry.source {
            Source::RawTextCounts { model, .. } => raw_text(model),
            Source::SingleUserCounts { trained, .. } => Training::SingleUserRequest {
                model: entry.request_model().unwrap().to_string(),
                trained: *trained,
            },
            Source::Tiktoken { encoding, .. } => raw_text(encoding),
            Source::HuggingFace { repo, .. } => raw_text(repo),
            // Published snapshots carry no URLs.
            Source::SentencePiece { .. } | Source::TokenizerJson { .. } => {
                raw_text(trained_on.expect("validated assignment").id().as_str())
            }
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
    /// The snapshot as JSON, or the rule of the published schema that it breaks.
    pub fn bundled(
        catalog: &ModelCatalog,
        fits: Vec<Fit>,
        images: &ImageCatalog,
        audio: &AudioCatalog,
    ) -> Result<String, String> {
        let tokenizers = catalog
            .entries()
            .map(|entry| {
                let assignment = match &entry.estimator {
                    Some(policy) if policy.scope == Scope::RawText => Assignment::RawText {
                        fit: policy.id.clone(),
                        // Only a tokenizer with equal counts points at another one's fit.
                        // validate_estimators has checked the evidence of every pinned file.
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
        let json = serde_json::to_string(&snapshot).map_err(|error| error.to_string())?;
        Self::decode(&json)?.validate()?;
        Ok(json)
    }
}

#[cfg(test)]
mod tests {
    use rstest::rstest;

    use super::*;
    use crate::{sources::SourceLock, Registry};

    /// A receiver of another algorithm with the donor's weights, published from a small catalog.
    #[rstest]
    #[case::equal_counts(true)]
    #[case::different_counts(false)]
    fn a_shared_sentencepiece_fit_names_the_donor(#[case] equal: bool) {
        let dir = tempfile::tempdir().unwrap();
        let digest = |c: &str| c.repeat(64);
        for (path, sha) in [("bpe/donor", "a"), ("unigram/receiver", "b")] {
            let url = format!("https://example.com/{sha}.model");
            let manifest = format!(
                "evidence = 'measured'\nlabel_source = '{url}'\n[[source]]\nkind = 'sentencepiece'\n\
                 url = '{url}'\nsha256 = '{}'\nmodels = ['{sha}']",
                digest(sha)
            );
            let path = dir.path().join(path).with_extension("toml");
            std::fs::create_dir(path.parent().unwrap()).unwrap();
            std::fs::write(path, manifest).unwrap();
        }
        let mut lock = SourceLock::default();
        for id in ["donor", "receiver"] {
            lock.fits.insert(id.into(), "donor".into());
        }
        let receiver_counts = if equal { "c" } else { "d" };
        lock.raw_counts = [
            (digest("a"), digest("c")),
            (digest("b"), digest(receiver_counts)),
        ]
        .into();
        let catalog = ModelCatalog::from_lock(dir.path(), lock).unwrap();

        let manifest = |family| {
            format!(
                "family = '{family}'\n[source]\ntype = 'sentencepiece'\n\
                 url = 'https://example.com/a.model'\nsha256 = '{}'",
                digest("a")
            )
        };
        let (donor, receiver) = (manifest("bpe"), manifest("unigram"));
        let mut manifests = vec![("donor", &*donor)];
        if !equal {
            manifests.push(("receiver", &*receiver));
        }
        let registry = Registry::from_manifests(&manifests).unwrap();
        catalog.validate_estimators(&registry).unwrap();

        let fits = registry
            .entries()
            .iter()
            .map(|entry| Fit::from_entry(&catalog, entry, "linear-v1", [1; 23]))
            .collect();
        let images = ImageCatalog::read(ImageCatalog::bundled_dir()).unwrap();
        let audio = AudioCatalog::read(AudioCatalog::bundled_dir()).unwrap();
        let error = Snapshot::bundled(&catalog, vec![], &images, &audio).unwrap_err();
        assert!(error.contains("fit assignment"), "{error}");
        let json = Snapshot::bundled(&catalog, fits, &images, &audio).unwrap();
        let snapshot = Snapshot::decode(&json).unwrap();
        assert_eq!(snapshot.fits.len(), manifests.len());
        for fit in &snapshot.fits {
            assert_eq!(fit.source_sha256, digest("a"));
            assert!(matches!(
                &fit.training,
                Training::RawText { source, counts_sha256: Some(counts) }
                    if source == "donor" && *counts == digest("c")
            ));
        }
        let receiver = snapshot.tokenizers.iter().find(|t| t.id == "receiver");
        let Assignment::RawText {
            fit,
            matching_raw_counts,
        } = &receiver.unwrap().assignment
        else {
            panic!("expected a raw-text fit");
        };
        assert_eq!(fit, if equal { "donor" } else { "receiver" });
        assert_eq!(*matching_raw_counts, equal.then(|| digest("c")));
    }
}
