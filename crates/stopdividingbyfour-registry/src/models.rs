use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
    sync::Arc,
};

use serde::{Deserialize, Serialize};

use crate::{Error, Framing, ModelId, ModelResolver, Result, TokenizerId};

#[derive(Debug, Clone, Eq, PartialEq, Serialize)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum LabelSource {
    Tiktoken {
        encoding: String,
    },
    HuggingFace {
        repo: String,
        revision: String,
        file: String,
        sha256: String,
    },
    SentencePiece {
        url: String,
        sha256: String,
    },
}

#[derive(Debug)]
pub struct CatalogEntry {
    name: String,
    pub label_source: Option<LabelSource>,
    pub kind: String,
    /// The whole tokenizer is pinned, not only its ranks or vocabulary.
    complete: bool,
}

impl CatalogEntry {
    pub fn id(&self) -> TokenizerId<'_> {
        TokenizerId(&self.name)
    }
}

/// A provider with an endpoint that counts the input tokens of a request.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum CountProvider {
    Anthropic,
    OpenAi,
}

/// How to count a model's tokens with its provider's endpoint.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
pub struct CountApi {
    pub provider: CountProvider,
    /// The tokens the endpoint adds to a request with one user message and nothing else. It includes
    /// what is added once per request, so it does not scale with the number of messages. `None`
    /// until measured, and then the endpoint can count whole requests but not text alone.
    pub single_message_overhead: Option<usize>,
}

/// The ways to count a known model's text tokens. All can be missing.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
pub struct CountSupport {
    /// The complete tokenizer is public and pinned.
    pub exact: bool,
    /// An estimator is trained for its tokenizer.
    pub estimate: bool,
    pub api: Option<CountApi>,
}

#[derive(Debug, Default)]
pub struct ModelCatalog {
    entries: BTreeMap<String, CatalogEntry>,
    models: BTreeMap<String, ModelTarget>,
    prefixes: BTreeMap<String, ModelTarget>,
    framings: BTreeMap<String, Framing>,
    count_apis: BTreeMap<String, CountApi>,
}

#[derive(Debug)]
struct ModelTarget {
    tokenizer: String,
    checkpoints: Arc<[LabelSource]>,
}

// `_` fields are for readers of the file. Listing them lets a misspelled field be an error.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Manifest {
    evidence: String,
    #[serde(rename = "note")]
    _note: Option<String>,
    #[serde(rename = "reference")]
    _reference: Option<String>,
    text_counts_sha256: Option<String>,
    label_source: Option<String>,
    #[serde(default)]
    variant: Vec<Variant>,
    #[serde(default)]
    mapping: Vec<Mapping>,
    #[serde(default)]
    count_api: Vec<CountApiManifest>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Mapping {
    #[serde(rename = "reference")]
    _reference: String,
    models: Vec<String>,
    framing: Option<Framing>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CountApiManifest {
    provider: CountProvider,
    #[serde(rename = "reference")]
    _reference: String,
    models: Vec<String>,
    #[serde(default)]
    single_message_overhead: BTreeMap<String, usize>,
}

#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct Variant {
    #[serde(rename = "reference")]
    _reference: Option<String>,
    #[serde(rename = "git_blob")]
    _git_blob: Option<String>,
    #[serde(rename = "controls_sha256")]
    _controls_sha256: Option<String>,
    file: Option<String>,
    sha256: Option<String>,
    url: Option<String>,
    encoding: Option<String>,
    checkpoints: BTreeMap<String, String>,
    models: Vec<String>,
    prefixes: Vec<String>,
}

impl Variant {
    fn checkpoint(&self, repo: &str) -> Option<LabelSource> {
        let file = self.file.as_ref().filter(|file| valid_path(file))?;
        let sha256 = self.sha256.as_ref().filter(|sha| hex(sha, 64))?;
        Some(LabelSource::HuggingFace {
            repo: repo.to_owned(),
            revision: self.checkpoints.get(repo)?.clone(),
            file: file.clone(),
            sha256: sha256.clone(),
        })
    }
}

fn hex(value: &str, length: usize) -> bool {
    value.len() == length
        && value
            .bytes()
            .all(|c| matches!(c, b'0'..=b'9' | b'a'..=b'f'))
}

fn valid_path(value: &str) -> bool {
    value.split('/').all(|s| {
        !matches!(s, "" | "." | "..")
            && s.bytes()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'.' | b'_' | b'-'))
    })
}

impl Manifest {
    fn source(&self, path: &Path) -> Result<Option<LabelSource>> {
        let invalid = |reason| Error::Manifest {
            path: path.to_owned(),
            reason,
        };
        let pin = match (
            &*self.evidence,
            &self.label_source,
            &self.text_counts_sha256,
        ) {
            ("measured", Some(pin), Some(digest)) if hex(digest, 64) => pin,
            ("documented" | "file" | "ranks" | "vocabulary", None, None) => return Ok(None),
            _ => {
                return Err(invalid(
                    "only measured groups require a label source and text count SHA-256",
                ))
            }
        };
        let mut matches = self.variant.iter().filter(|v| {
            v.encoding.as_ref() == Some(pin)
                || v.url.as_ref() == Some(pin)
                || v.checkpoints.contains_key(pin)
        });
        let Some(v) = matches.next() else {
            return Err(invalid("label_source does not identify a variant"));
        };
        if matches.next().is_some() {
            return Err(invalid("ambiguous label_source"));
        }
        let sha = v.sha256.as_ref().filter(|s| hex(s, 64));
        let source = match (&v.encoding, &v.url, &v.file, sha) {
            (Some(encoding), None, None, _)
                if v.checkpoints.is_empty() && TokenizerId::new(encoding).is_some() =>
            {
                LabelSource::Tiktoken {
                    encoding: encoding.clone(),
                }
            }
            (None, Some(url), None, Some(sha256))
                if v.checkpoints.is_empty() && url.starts_with("https://") =>
            {
                LabelSource::SentencePiece {
                    url: url.clone(),
                    sha256: sha256.clone(),
                }
            }
            (None, None, Some(_), _) => v
                .checkpoint(pin)
                .ok_or_else(|| invalid("invalid or incomplete label source pin"))?,
            _ => return Err(invalid("invalid or incomplete label source pin")),
        };
        Ok(Some(source))
    }
}

fn paths(dir: &Path) -> Result<Vec<PathBuf>> {
    let io = |source| Error::Io {
        path: dir.to_owned(),
        source,
    };
    fs::read_dir(dir)
        .map_err(io)?
        .map(|item| item.map(|e| e.path()).map_err(io))
        .collect()
}

impl ModelCatalog {
    /// The model catalog shipped with this crate: `<kind>/<tokenizer_id>.toml`.
    pub fn bundled_dir() -> &'static Path {
        Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/families"))
    }

    pub fn read(root: &Path) -> Result<Self> {
        let mut catalog = Self::default();
        for kind in paths(root)?.into_iter().filter(|p| p.is_dir()) {
            for path in paths(&kind)? {
                if path.extension().is_some_and(|ext| ext == "toml") {
                    catalog.insert(&path)?;
                }
            }
        }
        Ok(catalog)
    }

    fn insert(&mut self, path: &Path) -> Result<()> {
        let id = path
            .file_stem()
            .and_then(|s| s.to_str())
            .and_then(TokenizerId::new)
            .ok_or_else(|| Error::InvalidId {
                path: path.to_owned(),
            })?;
        let text = fs::read_to_string(path).map_err(|source| Error::Io {
            path: path.to_owned(),
            source,
        })?;
        let manifest: Manifest = toml::from_str(&text).map_err(|source| Error::Toml {
            path: path.to_owned(),
            source,
        })?;
        let invalid = |reason| Error::Manifest {
            path: path.to_owned(),
            reason,
        };
        let entry = CatalogEntry {
            name: id.as_str().to_owned(),
            label_source: manifest.source(path)?,
            kind: path
                .parent()
                .and_then(Path::file_name)
                .and_then(|s| s.to_str())
                .ok_or_else(|| invalid("invalid kind"))?
                .to_owned(),
            complete: matches!(&*manifest.evidence, "measured" | "file"),
        };
        if manifest.variant.is_empty() && manifest.mapping.is_empty() {
            return Err(invalid("expected a variant or model mapping"));
        }
        let add = |index: &mut BTreeMap<String, ModelTarget>, key: String, checkpoints| {
            if ModelId::new(&key).is_none() {
                return Err(invalid("invalid model ID or prefix"));
            }
            let target = ModelTarget {
                tokenizer: id.as_str().to_owned(),
                checkpoints,
            };
            if index.insert(key, target).is_some() {
                return Err(invalid("duplicate model ID or prefix"));
            }
            Ok(())
        };
        for mapping in manifest.mapping {
            for model in mapping.models {
                if let Some(framing) = mapping.framing {
                    self.framings.insert(model.clone(), framing);
                }
                add(&mut self.models, model, Arc::default())?;
            }
        }
        for variant in manifest.variant {
            // All checkpoints in one variant pin the same bytes. Keep their download
            // locations together because some repositories require authentication.
            let mut pins = Vec::new();
            for (repo, revision) in &variant.checkpoints {
                if !valid_path(repo) || repo.split('/').count() != 2 || !hex(revision, 40) {
                    return Err(invalid("expected owner/repository and a pinned revision"));
                }
                if let Some(pin) = variant.checkpoint(repo) {
                    pins.push(pin);
                }
            }
            if let Some(encoding) = &variant.encoding {
                pins.push(LabelSource::Tiktoken {
                    encoding: encoding.clone(),
                });
            }
            pins.sort_by_key(|pin| Some(pin) != entry.label_source.as_ref());
            let pins: Arc<[LabelSource]> = pins.into();
            for model in variant.checkpoints.into_keys().chain(variant.models) {
                add(&mut self.models, model, pins.clone())?;
            }
            for prefix in variant.prefixes {
                add(&mut self.prefixes, prefix, pins.clone())?;
            }
        }
        for CountApiManifest {
            provider,
            models,
            mut single_message_overhead,
            ..
        } in manifest.count_api
        {
            for model in models {
                if self
                    .models
                    .get(&model)
                    .is_none_or(|target| target.tokenizer != entry.name)
                {
                    return Err(invalid("count_api lists a model this file does not map"));
                }
                let mapped = self.framings.get(&model).map(|f| f.per_message + f.reply);
                let measured = single_message_overhead.remove(&model);
                if mapped.is_some() && measured.is_some() {
                    return Err(invalid(
                        "a model has both mapping framing and single_message_overhead",
                    ));
                }
                let api = CountApi {
                    provider,
                    single_message_overhead: measured.or(mapped),
                };
                if self.count_apis.insert(model, api).is_some() {
                    return Err(invalid("duplicate count_api model"));
                }
            }
            if !single_message_overhead.is_empty() {
                return Err(invalid(
                    "single_message_overhead for a model count_api does not list",
                ));
            }
        }
        if self.entries.insert(entry.name.clone(), entry).is_some() {
            return Err(invalid("duplicate tokenizer ID"));
        }
        Ok(())
    }

    pub fn get(&self, id: &str) -> Option<&CatalogEntry> {
        self.entries.get(id)
    }

    /// Resolves a model ID to its tokenizer ID and variant-specific label sources,
    /// checking exact matches first and then the longest matching prefix.
    pub fn resolve_target(&self, model: ModelId<'_>) -> Option<(TokenizerId<'_>, &[LabelSource])> {
        let model = model.as_str();
        self.models
            .get(model)
            .or_else(|| {
                self.prefixes
                    .iter()
                    .filter(|(prefix, _)| model.starts_with(prefix.as_str()))
                    .max_by_key(|(prefix, _)| prefix.len())
                    .map(|(_, target)| target)
            })
            .map(|target| (TokenizerId(&target.tokenizer), target.checkpoints.as_ref()))
    }

    /// Byte-identical download locations or encoding sources for a model or checkpoint ID.
    pub fn checkpoints(&self, model: &str) -> &[LabelSource] {
        ModelId::new(model)
            .and_then(|id| self.resolve_target(id))
            .map_or(&[], |(_, sources)| sources)
    }

    /// The framing measured for an exact model ID, if any.
    pub fn framing(&self, model: &str) -> Option<Framing> {
        self.framings.get(model).copied()
    }

    /// The provider endpoint that counts an exact model ID, if any.
    pub fn count_api(&self, model: &str) -> Option<CountApi> {
        self.count_apis.get(model).copied()
    }

    /// The ways to count a model's text, or `None` for an unknown model. `estimators` is the
    /// registry of trained tokenizers.
    pub fn count_support(
        &self,
        model: ModelId<'_>,
        estimators: &crate::Registry,
    ) -> Option<CountSupport> {
        let (tokenizer, pins) = self.resolve_target(model)?;
        let entry = self.get(tokenizer.as_str())?;
        Some(CountSupport {
            exact: entry.complete && (!pins.is_empty() || entry.label_source.is_some()),
            estimate: estimators.get(tokenizer.as_str()).is_some(),
            api: self.count_api(model.as_str()),
        })
    }

    pub fn models(&self) -> impl Iterator<Item = (&str, TokenizerId<'_>)> {
        self.models
            .iter()
            .map(|(model, target)| (model.as_str(), TokenizerId(&target.tokenizer)))
    }

    pub fn entries(&self) -> impl Iterator<Item = &CatalogEntry> {
        self.entries.values()
    }
}

impl ModelResolver<crate::Text> for ModelCatalog {
    fn exact(&self, model: &str) -> Option<TokenizerId<'_>> {
        self.models
            .get(model)
            .map(|target| TokenizerId(&target.tokenizer))
    }

    fn prefixes(&self) -> impl Iterator<Item = (&str, TokenizerId<'_>)> {
        self.prefixes
            .iter()
            .map(|(prefix, target)| (prefix.as_str(), TokenizerId(&target.tokenizer)))
    }
}

#[cfg(test)]
mod tests {
    use rstest::{fixture, rstest};

    use super::*;

    #[fixture]
    fn bpe_dir() -> (tempfile::TempDir, PathBuf) {
        let dir = tempfile::tempdir().unwrap();
        let bpe = dir.path().join("bpe");
        fs::create_dir(&bpe).unwrap();
        (dir, bpe)
    }

    #[rstest]
    #[case::exact_beats_prefix("test-v2-special", Some("known"))]
    #[case::longer_prefix_wins("test-v2-x", Some("new"))]
    #[case::shorter_prefix("test-x", Some("base"))]
    #[case::unmatched("base", None)]
    fn exact_model_ids_take_precedence_over_the_longest_prefix(
        bpe_dir: (tempfile::TempDir, PathBuf),
        #[case] model: &str,
        #[case] expected: Option<&str>,
    ) {
        let (dir, kind) = bpe_dir;
        for (id, prefix) in [("base", "test-"), ("new", "test-v2-")] {
            let manifest = format!(
                r#"
evidence = "measured"
label_source = "{id}"
text_counts_sha256 = "{}"
[[variant]]
encoding = "{id}"
prefixes = ["{prefix}"]
"#,
                "a".repeat(64)
            );
            fs::write(kind.join(format!("{id}.toml")), manifest).unwrap();
        }
        fs::write(
            kind.join("known.toml"),
            "evidence = 'documented'\n[[mapping]]\nreference = 'https://example.com'\nmodels = ['test-v2-special']",
        )
        .unwrap();
        let catalog = ModelCatalog::read(dir.path()).unwrap();
        let resolved = catalog.resolve(ModelId::new(model).unwrap());
        assert_eq!(resolved.map(|id| id.as_str()), expected);
    }

    #[rstest]
    fn label_source_selects_the_named_checkpoint_and_rejects_missing_or_duplicate_pins(
        bpe_dir: (tempfile::TempDir, PathBuf),
    ) {
        let (dir, kind) = bpe_dir;
        let file = kind.join("sample.toml");
        let header = format!(
            "evidence = 'measured'\nlabel_source = 'org/model'\ntext_counts_sha256 = '{}'\n",
            "a".repeat(64)
        );
        let pin = format!(
            r#"
[[variant]]
file = "tokenizer.json"
sha256 = "{}"
[variant.checkpoints]
"org/model" = "{}"
"#,
            "b".repeat(64),
            "c".repeat(40)
        );
        fs::write(&file, &header).unwrap();
        assert!(ModelCatalog::read(dir.path()).is_err());
        fs::write(&file, format!("{header}{pin}{pin}")).unwrap();
        assert!(ModelCatalog::read(dir.path()).is_err());
        fs::write(&file, format!("{header}{pin}")).unwrap();
        let catalog = ModelCatalog::read(dir.path()).unwrap();
        let id = catalog.resolve(ModelId::new("org/model").unwrap()).unwrap();
        assert_eq!(
            catalog.get(id.as_str()).unwrap().label_source,
            Some(LabelSource::HuggingFace {
                repo: "org/model".into(),
                revision: "c".repeat(40),
                file: "tokenizer.json".into(),
                sha256: "b".repeat(64),
            })
        );
    }

    #[rstest]
    fn a_checkpoint_cannot_resolve_to_two_tokenizers(bpe_dir: (tempfile::TempDir, PathBuf)) {
        let (dir, bpe) = bpe_dir;
        let mapping = "evidence = 'documented'\n[[mapping]]\nreference = 'https://example.com'\nmodels = ['org/name']";
        fs::write(bpe.join("a.toml"), mapping).unwrap();
        fs::write(
            bpe.join("b.toml"),
            format!(
                "evidence = 'file'\n[[variant]]\n[variant.checkpoints]\n'org/name' = '{}'",
                "a".repeat(40)
            ),
        )
        .unwrap();
        assert!(ModelCatalog::read(dir.path()).is_err());
    }

    const API: &str = "evidence = 'documented'
[[mapping]]
reference = 'https://example.com'
models = ['m']
[[count_api]]
provider = 'openai'
reference = 'https://example.com'
";

    #[rstest]
    #[case::uncalibrated("models = ['m']", Some(None))]
    #[case::calibrated(
        "models = ['m']\n[count_api.single_message_overhead]\nm = 7",
        Some(Some(7))
    )]
    #[case::unmapped_model("models = ['m', 'other']", None)]
    #[case::repeated_model("models = ['m', 'm']", None)]
    #[case::overhead_of_unlisted_model(
        "models = ['m']\n[count_api.single_message_overhead]\nother = 7",
        None
    )]
    #[case::misspelled_field("models = ['m']\nmodel = 'm'", None)]
    fn count_api_lists_models_of_its_file(
        bpe_dir: (tempfile::TempDir, PathBuf),
        #[case] fields: &str,
        #[case] overhead: Option<Option<usize>>,
    ) {
        let (dir, bpe) = bpe_dir;
        fs::write(bpe.join("a.toml"), format!("{API}{fields}")).unwrap();
        let api = ModelCatalog::read(dir.path())
            .ok()
            .map(|catalog| catalog.count_api("m").unwrap());
        let expected = overhead.map(|single_message_overhead| CountApi {
            provider: CountProvider::OpenAi,
            single_message_overhead,
        });
        assert_eq!(api, expected);
    }

    #[rstest]
    #[case::manifest("evidense = 'file'\n[[variant]]\nprefixes = ['a-']")]
    #[case::variant("[[variant]]\nprefixs = ['a-']")]
    #[case::mapping("[[mapping]]\nreference = 'https://example.com'\nmodels = ['a']\nnotes = ''")]
    fn misspelled_fields_are_errors(bpe_dir: (tempfile::TempDir, PathBuf), #[case] fields: &str) {
        let (dir, bpe) = bpe_dir;
        fs::write(
            bpe.join("a.toml"),
            format!("evidence = 'documented'\n{fields}"),
        )
        .unwrap();
        assert!(matches!(
            ModelCatalog::read(dir.path()),
            Err(Error::Toml { .. })
        ));
    }

    #[rstest]
    #[case::tokenizer_and_estimator("gpt-5", true, true, None)]
    #[case::tokenizer("Qwen/Qwen3-8B", true, false, None)]
    #[case::ranks_only("moonshotai/Kimi-K2-Instruct", false, false, None)]
    #[case::estimator_and_api("claude-sonnet-5-5", false, true, Some((CountProvider::Anthropic, Some(8))))]
    #[case::api("claude-sonnet-4-6", false, false, Some((CountProvider::Anthropic, Some(7))))]
    #[case::openai_api("gpt-6.3-astra", false, false, Some((CountProvider::OpenAi, Some(6))))]
    #[case::nothing("amazon.nova-2-lite-v1:0", false, false, None)]
    fn count_support_of_bundled_models(
        #[case] model: &str,
        #[case] exact: bool,
        #[case] estimate: bool,
        #[case] api: Option<(CountProvider, Option<usize>)>,
    ) {
        let catalog = ModelCatalog::read(ModelCatalog::bundled_dir()).unwrap();
        let estimators = crate::Registry::read(crate::Registry::bundled_dir()).unwrap();
        let support = |model| catalog.count_support(ModelId::new(model).unwrap(), &estimators);
        let api = api.map(|(provider, single_message_overhead)| CountApi {
            provider,
            single_message_overhead,
        });
        let expected = CountSupport {
            exact,
            estimate,
            api,
        };
        assert_eq!(support(model), Some(expected));
        assert_eq!(support("no-such-model"), None);
    }
}
