use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
    sync::Arc,
};

use serde::{Deserialize, Serialize};

use crate::{
    snapshot::hex,
    sources::{
        declarations, parse_toml, read, repository, valid_path, Artifact, Declarations,
        MatchReason, Probes, Rule, SourceLock, LOCK, RULES,
    },
    CountProvider, Error, EstimatorAssignment, EstimatorId, Framing, GeminiFraming, ModelId,
    ModelResolver, RawFrame, Result, Source, TokenizerFamily, TokenizerId,
};

#[derive(Debug, Clone, Eq, PartialEq, Deserialize, Serialize)]
#[serde(tag = "type", rename_all = "lowercase", deny_unknown_fields)]
pub enum LabelSource {
    #[serde(rename = "raw_text_counts")]
    RawTextCounts {
        model: String,
    },
    Tiktoken {
        encoding: String,
    },
    HuggingFace {
        repo: String,
        revision: String,
        file: String,
        sha256: String,
    },
    #[serde(rename = "tokenizer_json")]
    TokenizerJson {
        url: String,
        sha256: String,
    },
    Tekken {
        url: String,
        sha256: String,
    },
    SentencePiece {
        url: String,
        sha256: String,
    },
}

/// SHA-256 of the rank file of each measured encoding.
const TIKTOKEN_FILES: [(&str, &str); 4] = [
    (
        "cl100k_base",
        "223921b76ee99bde995b7ff738513eef100fb51d18c93597a113bcffe865b2a7",
    ),
    (
        "o200k_base",
        "446a9538cb6c348e3516120d7c08b09f57c36495e2acfffe59a5bf8b0cfb1a2d",
    ),
    (
        "p50k_base",
        "94b5ca7dff4d00767bc256fdd1b27e5b17361d7b8a5f968547f9f23eb70d2069",
    ),
    (
        "r50k_base",
        "306cd27f03c1a714eca7108e03d66b7dc042abe8c258b44c199a7ed9838dd930",
    ),
];

impl LabelSource {
    /// The registry pin of a fit trained on these labels. `labels_sha256` is the label file's
    /// digest, which pins hosted counts.
    pub fn pin(&self, labels_sha256: &str) -> std::result::Result<Source, &'static str> {
        Ok(match self.clone() {
            Self::RawTextCounts { model } => Source::RawTextCounts {
                model,
                sha256: labels_sha256.to_owned(),
            },
            Self::Tiktoken { encoding } => {
                let (_, sha256) = TIKTOKEN_FILES
                    .into_iter()
                    .find(|(name, _)| *name == encoding)
                    .ok_or("the tiktoken encoding has no known rank file")?;
                Source::Tiktoken {
                    url: format!(
                        "https://openaipublic.blob.core.windows.net/encodings/{encoding}.tiktoken"
                    ),
                    encoding,
                    sha256: sha256.to_owned(),
                }
            }
            Self::HuggingFace {
                repo,
                revision,
                file,
                sha256,
            } => Source::HuggingFace {
                repo,
                revision,
                file,
                sha256,
            },
            Self::SentencePiece { url, sha256 } => Source::SentencePiece { url, sha256 },
            Self::TokenizerJson { url, sha256 } => Source::TokenizerJson { url, sha256 },
            Self::Tekken { .. } => {
                return Err("a fit cannot pin a direct tekken.json URL; use the file on the Hub")
            }
        })
    }

    /// The key of these labels in the lock's count evidence. Hosted counts have none.
    pub fn counts_key(&self) -> Option<&str> {
        match self {
            Self::RawTextCounts { .. } => None,
            Self::Tiktoken { encoding } => Some(encoding),
            Self::HuggingFace { sha256, .. }
            | Self::SentencePiece { sha256, .. }
            | Self::TokenizerJson { sha256, .. }
            | Self::Tekken { sha256, .. } => Some(sha256),
        }
    }

    /// A registry-pinned file or mirror. Built-in encodings need no download.
    pub fn url(&self) -> Option<String> {
        match self {
            Self::HuggingFace {
                repo,
                revision,
                file,
                ..
            } => Some(format!(
                "https://huggingface.co/{repo}/resolve/{revision}/{file}"
            )),
            Self::TokenizerJson { url, .. }
            | Self::Tekken { url, .. }
            | Self::SentencePiece { url, .. } => Some(url.clone()),
            Self::RawTextCounts { .. } | Self::Tiktoken { .. } => None,
        }
    }
}

#[derive(Debug)]
pub struct CatalogEntry {
    name: String,
    pub label_source: Option<LabelSource>,
    /// Mirrors of the label source, or the sole file of an unmeasured tokenizer.
    /// Kept independently of model IDs so an alias cannot redirect another lookup.
    pub default_sources: Arc<[LabelSource]>,
    pub kind: String,
    /// The raw-text fit that the lock assigns, or the request fit that the family file declares.
    pub estimator: Option<EstimatorPolicy>,
    /// The provider model whose counts trained the request fit.
    request_model: Option<String>,
    /// Why a tokenizer with labels has no fit.
    pub exclude: Option<String>,
    /// The whole tokenizer is pinned, not only its ranks or vocabulary.
    pub(crate) complete: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Scope {
    RawText,
    SingleUserRequest,
}

/// The published fit that a tokenizer uses.
#[derive(Clone, Debug, Serialize)]
pub struct EstimatorPolicy {
    pub id: String,
    pub scope: Scope,
}

#[derive(Debug)]
pub struct ResolvedText<'a> {
    pub tokenizer: &'a CatalogEntry,
    pub sources: &'a [LabelSource],
    pub reason: MatchReason,
    pub framing: Option<Framing>,
    pub api: Option<CountApi>,
    pub raw_frame: Option<RawFrame>,
}

impl ResolvedText<'_> {
    pub fn allows_exact(&self) -> bool {
        let name = self.tokenizer.id().as_str();
        self.sources
            .iter()
            .any(|source| matches!(source, LabelSource::Tiktoken { encoding } if encoding == name))
    }

    /// Compact description for offline and online engine binding.
    pub fn spec(&self, model: &str) -> crate::ModelSpec {
        if self
            .tokenizer
            .estimator
            .as_ref()
            .is_some_and(|policy| policy.scope == Scope::SingleUserRequest)
        {
            let spec = crate::ModelSpec::request(model)
                .expect("validated model")
                .with_assignment(self.tokenizer.estimator_id());
            return spec
                .with_framing(self.framing.unwrap_or(Framing::NONE))
                .expect("validated framing");
        }
        let spec = crate::ModelSpec::text(self.tokenizer.id().as_str())
            .expect("validated tokenizer")
            .with_assignment(self.tokenizer.estimator_id());
        let spec = match self.raw_frame {
            Some(frame) => spec.with_raw_frame(frame),
            None => spec,
        };
        if self.allows_exact() {
            spec
        } else {
            spec.checkpoint()
        }
    }
}

impl CatalogEntry {
    /// Whether the evidence covers the whole tokenizer, including preprocessing.
    pub fn is_complete(&self) -> bool {
        self.complete
    }

    pub fn estimator_id(&self) -> Option<EstimatorId<'_>> {
        self.estimator
            .as_ref()
            .map(|policy| EstimatorId(&policy.id))
    }

    pub fn family(&self) -> TokenizerFamily {
        self.kind.parse().unwrap_or(TokenizerFamily::Unknown)
    }

    /// Whether equal raw counts can identify this tokenizer, which needs a local label source.
    pub fn matches_raw_counts(&self) -> bool {
        self.label_source
            .as_ref()
            .is_some_and(|labels| labels.counts_key().is_some())
    }

    pub fn id(&self) -> TokenizerId<'_> {
        TokenizerId(&self.name)
    }
}

/// How to count a model's tokens with its provider's endpoint.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
pub struct CountApi {
    pub provider: CountProvider,
    /// The tokens the endpoint adds to a request with one user message and nothing else. It includes
    /// what is added once per request, so it does not scale with the number of messages. `None`
    /// until measured, and then the endpoint can count whole requests but not text alone.
    pub single_message_overhead: Option<usize>,
    /// Role-dependent overhead for Gemini text conversations.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub gemini_framing: Option<GeminiFraming>,
}

impl CountApi {
    /// Local formatting supported by raw tokenizer counters.
    pub fn raw_frame(self) -> Option<RawFrame> {
        let cost = u16::try_from(self.single_message_overhead?).ok()?;
        match self.provider {
            CountProvider::Mistral => Some(RawFrame::Mistral(cost)),
            CountProvider::OpenAi => Some(RawFrame::OpenAi(cost)),
            CountProvider::Anthropic | CountProvider::Gemini => None,
        }
    }

    /// Remove the measured single-user frame from a hosted raw-text probe.
    pub fn raw_text_tokens(self, total: usize) -> Option<usize> {
        Some(total.saturating_sub(self.single_message_overhead?))
    }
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

#[derive(Debug)]
struct Fingerprint {
    tokenizer: String,
    pins: Vec<LabelSource>,
}

#[derive(Debug, Default)]
pub struct ModelCatalog {
    entries: BTreeMap<String, CatalogEntry>,
    config_rules: BTreeMap<(String, usize), String>,
    probes: Probes,
    raw_counts: BTreeMap<String, String>,
    fits: BTreeMap<String, String>,
    fingerprints: BTreeMap<String, Fingerprint>,
    models: BTreeMap<String, ModelTarget>,
    prefixes: BTreeMap<String, ModelTarget>,
    framings: BTreeMap<String, Framing>,
    raw_frames: BTreeMap<String, RawFrame>,
    count_apis: BTreeMap<String, CountApi>,
}

#[derive(Debug)]
struct ModelTarget {
    tokenizer: String,
    checkpoints: Option<Arc<[LabelSource]>>,
    reason: MatchReason,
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
    // Older catalogs include the survey digest. Only its format was ever checked.
    #[serde(rename = "text_counts_sha256")]
    legacy_text_digest: Option<String>,
    label_source: Option<String>,
    #[serde(default)]
    source: Vec<SourceSpec>,
    estimator: Option<RequestEstimator>,
    exclude: Option<String>,
    #[serde(default)]
    count_api: Vec<CountApiManifest>,
    #[serde(default)]
    raw_frame: Vec<RawFrameManifest>,
}

/// A fit of single-user request counts. The lock's `[fits]` assigns raw-text fits.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RequestEstimator {
    id: String,
    scope: Scope,
    train_on: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawFrameManifest {
    models: Vec<String>,
    frame: RawFrame,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CountApiManifest {
    provider: CountProvider,
    #[serde(rename = "reference")]
    _reference: String,
    models: Vec<String>,
    #[serde(default)]
    single_message_overhead: BTreeMap<String, u16>,
    gemini_framing: Option<GeminiFraming>,
}

#[derive(Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
enum SourceKind {
    HuggingFace,
    Tiktoken,
    SentencePiece,
    Tekken,
    #[serde(rename = "tokenizer_json")]
    TokenizerJson,
    Provider,
    /// Measured text counts authorize estimator reuse without inheriting an encoder.
    #[serde(rename = "count_match")]
    CountMatch,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SourceSpec {
    kind: SourceKind,
    /// Opt in to serving native SentencePiece files previously used only for labels.
    #[serde(default)]
    serve: bool,
    reference: Option<String>,
    git_blob: Option<String>,
    controls_sha256: Option<String>,
    file: Option<String>,
    sha256: Option<String>,
    url: Option<String>,
    encoding: Option<String>,
    #[serde(default)]
    checkpoints: BTreeMap<String, String>,
    #[serde(default)]
    models: Vec<String>,
    #[serde(default)]
    prefixes: Vec<String>,
    framing: Option<Framing>,
    #[serde(skip)]
    reason: Option<MatchReason>,
}

impl SourceSpec {
    fn locked(a: Artifact) -> Self {
        Self {
            kind: SourceKind::HuggingFace,
            serve: false,
            file: Some(a.file),
            sha256: Some(a.sha256),
            checkpoints: a.checkpoints,
            controls_sha256: a.controls_sha256,
            reason: Some(a.reason),
            reference: None,
            git_blob: None,
            url: None,
            encoding: None,
            models: vec![],
            prefixes: vec![],
            framing: None,
        }
    }

    fn valid(&self) -> bool {
        if (self.serve && self.kind != SourceKind::SentencePiece)
            || self.controls_sha256.as_ref().is_some_and(|s| !hex(s, 64))
            || self.sha256.as_ref().is_some_and(|s| !hex(s, 64))
            || (self.kind != SourceKind::Provider && self.framing.is_some())
        {
            return false;
        }
        match (&self.kind, &self.file, &self.encoding, &self.url) {
            (SourceKind::HuggingFace, Some(file), None, None) => {
                valid_path(file)
                    && !self.checkpoints.is_empty()
                    && matches!(
                        (&self.sha256, &self.git_blob),
                        (Some(_), None) | (None, Some(_))
                    )
                    && self.git_blob.as_ref().is_none_or(|s| hex(s, 40))
            }
            _ if !self.checkpoints.is_empty() || self.git_blob.is_some() => false,
            (
                SourceKind::SentencePiece | SourceKind::Tekken | SourceKind::TokenizerJson,
                None,
                None,
                Some(url),
            ) => self.sha256.is_some() && url.starts_with("https://"),
            (SourceKind::Tiktoken, None, Some(encoding), None) => {
                self.sha256.is_none() && TokenizerId::new(encoding).is_some()
            }
            (SourceKind::Provider | SourceKind::CountMatch, None, None, None) => {
                self.sha256.is_none()
                    && self.reference.is_some()
                    && !self.models.is_empty()
                    && self.prefixes.is_empty()
                    && self.controls_sha256.is_none()
            }
            _ => false,
        }
    }

    fn direct(&self) -> Option<LabelSource> {
        let url = self.url.clone()?;
        let sha256 = self.sha256.clone()?;
        match self.kind {
            SourceKind::SentencePiece => Some(LabelSource::SentencePiece { url, sha256 }),
            SourceKind::TokenizerJson => Some(LabelSource::TokenizerJson { url, sha256 }),
            SourceKind::Tekken => Some(LabelSource::Tekken { url, sha256 }),
            _ => None,
        }
    }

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

impl Manifest {
    fn source(&self, path: &Path) -> Result<Option<LabelSource>> {
        let invalid = |reason| Error::Manifest {
            path: path.to_owned(),
            reason,
        };
        let pin = match (
            &*self.evidence,
            &self.label_source,
            &self.legacy_text_digest,
        ) {
            ("measured", Some(pin), digest) if digest.as_ref().is_none_or(|d| hex(d, 64)) => pin,
            ("provider_counts", Some(model), None) => {
                if ModelId::new(model).is_none()
                    || self
                        .source
                        .iter()
                        .any(|s| s.kind != SourceKind::Provider || s.framing.is_some())
                    || !self.source.iter().any(|s| s.models.contains(model))
                {
                    return Err(invalid(
                        "raw provider counts require an explicit, unframed training model",
                    ));
                }
                return Ok(Some(LabelSource::RawTextCounts {
                    model: model.clone(),
                }));
            }
            ("documented" | "file" | "ranks" | "vocabulary", None, None) => return Ok(None),
            _ => {
                return Err(invalid(
                    "invalid label source or text count SHA-256 for this evidence",
                ))
            }
        };
        let mut matches = self.source.iter().filter(|v| {
            v.encoding.as_ref() == Some(pin)
                || v.url.as_ref() == Some(pin)
                || v.checkpoints.contains_key(pin)
        });
        let Some(v) = matches.next() else {
            return Err(invalid("label_source does not identify a source"));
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
            (None, Some(_), None, Some(_)) => {
                v.direct().ok_or_else(|| invalid("invalid direct source"))?
            }
            (None, None, Some(_), _) => v
                .checkpoint(pin)
                .ok_or_else(|| invalid("invalid or incomplete label source pin"))?,
            _ => return Err(invalid("invalid or incomplete label source pin")),
        };
        Ok(Some(source))
    }
}

impl ModelCatalog {
    /// The model catalog shipped with this crate: `<kind>/<tokenizer_id>.toml`.
    pub fn bundled_dir() -> &'static Path {
        Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/families"))
    }

    pub fn read(root: &Path) -> Result<Self> {
        Self::from_lock(root, SourceLock::read(root)?)
    }

    pub fn from_lock(root: &Path, lock: SourceLock) -> Result<Self> {
        let catalog = Self::parse(root, &declarations(root)?, lock)?;
        catalog.validate()?;
        Ok(catalog)
    }

    /// The catalog that `files` declare, by path relative to `root`. Reads nothing: `root` only
    /// names the files in errors. Call [`Self::validate`] to check `[fits]` and its evidence.
    pub fn parse(root: &Path, files: &BTreeMap<PathBuf, String>, lock: SourceLock) -> Result<Self> {
        lock.validate(root)?;
        let mut locked: BTreeMap<String, Vec<Artifact>> = BTreeMap::new();
        for artifact in lock.artifact {
            locked
                .entry(artifact.tokenizer.clone())
                .or_default()
                .push(artifact);
        }
        let mut catalog = Self::default();
        let rules = Path::new(RULES);
        for (name, text) in files.iter().filter(|(name, _)| *name != rules) {
            let path = root.join(name);
            let id = path.file_stem().and_then(|s| s.to_str());
            let artifacts = id.and_then(|id| locked.remove(id)).unwrap_or_default();
            catalog.insert(&path, parse_toml(&path, text)?, artifacts)?;
        }
        if !locked.is_empty() {
            return Err(Error::Manifest {
                path: root.join(LOCK),
                reason: "missing tokenizer family for locked artifact",
            });
        }
        catalog.raw_counts = lock.raw_counts;
        catalog.assign(lock.fits);
        catalog.probes = lock.probes;
        if let Some(text) = files.get(rules) {
            catalog.declare(&root.join(rules), text)?;
        }
        Ok(catalog)
    }

    /// Overlay a private source file without copying the bundled registry.
    pub fn with_sources(mut self, path: &Path) -> Result<Self> {
        self.declare(path, &read(path)?)?;
        self.check_config_rules(path)?;
        Ok(self)
    }

    /// A model config nominates only a tokenizer whose raw counts can be probed.
    fn check_config_rules(&self, path: &Path) -> Result<()> {
        let mut tokenizers = self.config_rules.values();
        if tokenizers.any(|id| !self.probes.counts.contains_key(id)) {
            return Err(Error::Manifest {
                path: path.into(),
                reason: "a model config needs a tokenizer with probe counts",
            });
        }
        Ok(())
    }

    fn declare(&mut self, path: &Path, text: &str) -> Result<()> {
        let declarations: Declarations = parse_toml(path, text)?;
        let invalid = |reason| Error::Manifest {
            path: path.into(),
            reason,
        };
        let mut aliases = std::collections::BTreeSet::new();
        let mut configs = std::collections::BTreeSet::new();
        for rule in declarations.source {
            match rule {
                Rule::Alias { models, tokenizer } => {
                    let entry = self
                        .get(&tokenizer)
                        .ok_or_else(|| invalid("unknown alias tokenizer"))?;
                    if models.is_empty()
                        || entry
                            .estimator
                            .as_ref()
                            .is_some_and(|p| p.scope == Scope::SingleUserRequest)
                    {
                        return Err(invalid("expected raw text aliases"));
                    }
                    for model in models {
                        if ModelId::new(&model).is_none() || !aliases.insert(model.clone()) {
                            return Err(invalid("invalid or duplicate alias"));
                        }
                        self.framings.remove(&model);
                        self.raw_frames.remove(&model);
                        self.count_apis.remove(&model);
                        self.models.insert(
                            model,
                            ModelTarget {
                                tokenizer: tokenizer.clone(),
                                checkpoints: None,
                                reason: MatchReason::Explicit,
                            },
                        );
                    }
                }
                Rule::HuggingFace {
                    model_type,
                    vocab_size,
                    tokenizer,
                } => {
                    if model_type.is_empty()
                        || vocab_size == 0
                        || self.get(&tokenizer).is_none()
                        || !configs.insert((model_type.clone(), vocab_size))
                    {
                        return Err(invalid(
                            "expected a unique model config and a known tokenizer",
                        ));
                    }
                    self.config_rules
                        .insert((model_type, vocab_size), tokenizer);
                }
            }
        }
        Ok(())
    }

    /// A known base repository or a matching architecture and vocabulary can nominate
    /// a tokenizer. Require agreement on raw text and reject conflicting nominations.
    pub fn match_checkpoint(
        &self,
        bases: &[String],
        config: Option<(&str, usize)>,
        family: TokenizerFamily,
        counts: &[usize],
    ) -> Option<(&CatalogEntry, MatchReason)> {
        let mut candidates = bases
            .iter()
            .filter(|repo| repository(repo))
            .filter_map(|repo| self.models.get(repo))
            .filter(|target| {
                target
                    .checkpoints
                    .as_ref()
                    .is_some_and(|pins| !pins.is_empty())
            })
            .map(|target| (target.tokenizer.as_str(), MatchReason::BaseModel))
            .chain(
                config
                    .and_then(|(kind, size)| self.config_rules.get(&(kind.to_owned(), size)))
                    .map(|id| (id.as_str(), MatchReason::ModelConfig)),
            );
        let (id, reason) = candidates.next()?;
        let entry = self.get(id)?;
        if candidates.any(|(other, _)| other != id)
            || entry.family() != family
            || !entry.matches_raw_counts()
            || self.probes.counts.get(id)? != counts
        {
            return None;
        }
        Some((entry, reason))
    }

    pub fn probe_texts(&self) -> &[String] {
        &self.probes.texts
    }

    fn insert(
        &mut self,
        path: &Path,
        mut manifest: Manifest,
        artifacts: Vec<Artifact>,
    ) -> Result<()> {
        let id = path
            .file_stem()
            .and_then(|s| s.to_str())
            .and_then(TokenizerId::new)
            .ok_or_else(|| Error::InvalidId {
                path: path.to_owned(),
            })?;
        let invalid = |reason| Error::Manifest {
            path: path.to_owned(),
            reason,
        };
        let kind = path
            .parent()
            .and_then(Path::file_name)
            .and_then(|s| s.to_str())
            .ok_or_else(|| invalid("invalid kind"))?;
        // These provider directories describe units rather than segmentation algorithms.
        if !matches!(kind, "byte-patches" | "bytes" | "character") {
            kind.parse::<TokenizerFamily>()?;
        }
        for artifact in artifacts {
            if artifact.family.as_str() != kind {
                return Err(invalid("locked tokenizer algorithm disagrees with family"));
            }
            // A new mirror may match a file declared inline with provider aliases.
            if let Some(source) = manifest.source.iter_mut().find(|source| {
                source.file.as_ref() == Some(&artifact.file)
                    && source.sha256.as_ref() == Some(&artifact.sha256)
            }) {
                for (repo, revision) in artifact.checkpoints {
                    if source.checkpoints.insert(repo, revision).is_some() {
                        return Err(invalid("duplicate checkpoint in inline source and lock"));
                    }
                }
            } else {
                manifest.source.push(SourceSpec::locked(artifact));
            }
        }
        if manifest.source.is_empty() || !manifest.source.iter().all(SourceSpec::valid) {
            return Err(invalid("expected valid sources for the declared kind"));
        }
        if let Some(request) = &manifest.estimator {
            if request.scope != Scope::SingleUserRequest {
                return Err(invalid(
                    "[fits] in sources.lock.toml assigns raw-text estimators",
                ));
            }
            if EstimatorId::new(&request.id).is_none() || ModelId::new(&request.train_on).is_none()
            {
                return Err(invalid("invalid estimator ID or training source"));
            }
            if manifest.label_source.is_some()
                || manifest
                    .source
                    .iter()
                    .any(|s| s.kind != SourceKind::Provider)
                || !manifest
                    .source
                    .iter()
                    .any(|s| s.models.contains(&request.train_on))
            {
                return Err(invalid(
                    "a request estimator requires an explicit provider model and no raw-text labels",
                ));
            }
        }
        if manifest
            .exclude
            .as_ref()
            .is_some_and(|reason| reason.trim().is_empty() || manifest.label_source.is_none())
        {
            return Err(invalid("exclude requires a reason and a label_source"));
        }
        // Identical bytes at different paths still give an unambiguous default.
        let single_file = manifest.evidence == "file"
            && manifest.source.iter().skip(1).all(|source| {
                source.sha256.is_some() && source.sha256 == manifest.source[0].sha256
            });
        let mut default_sources = Vec::new();
        let label_source = manifest.source(path)?;
        let (estimator, request_model) = manifest
            .estimator
            .map(
                |RequestEstimator {
                     id,
                     scope,
                     train_on,
                 }| { (EstimatorPolicy { id, scope }, train_on) },
            )
            .unzip();
        let mut entry = CatalogEntry {
            default_sources: Arc::default(),
            name: id.as_str().to_owned(),
            label_source,
            kind: kind.to_owned(),
            estimator,
            request_model,
            exclude: manifest.exclude,
            complete: matches!(&*manifest.evidence, "measured" | "file"),
        };
        let add = |index: &mut BTreeMap<String, ModelTarget>, key: String, checkpoints, reason| {
            if ModelId::new(&key).is_none() {
                return Err(invalid("invalid model ID or prefix"));
            }
            if let Some(target) = index.get(&key) {
                return Err(Error::DuplicateModel {
                    path: path.to_owned(),
                    other: target.tokenizer.clone(),
                    model: key,
                });
            }
            let target = ModelTarget {
                tokenizer: id.as_str().to_owned(),
                checkpoints,
                reason,
            };
            index.insert(key, target);
            Ok(())
        };
        for source in manifest.source {
            let reason = if source.kind == SourceKind::CountMatch {
                MatchReason::MatchingRawCounts
            } else {
                source.reason.unwrap_or(MatchReason::Explicit)
            };
            if let Some(framing) = source.framing {
                if !framing.is_valid() {
                    return Err(invalid("framing exceeds the supported limits"));
                }
                for model in &source.models {
                    self.framings.insert(model.clone(), framing);
                }
            }
            // All checkpoints in one source pin the same bytes.
            let mut pins = Vec::new();
            for (repo, revision) in &source.checkpoints {
                if !valid_path(repo) || repo.split('/').count() != 2 || !hex(revision, 40) {
                    return Err(invalid("expected owner/repository and a pinned revision"));
                }
                if let Some(pin) = source.checkpoint(repo) {
                    pins.push(pin);
                }
            }
            if let Some(encoding) = &source.encoding {
                pins.push(LabelSource::Tiktoken {
                    encoding: encoding.clone(),
                });
            }
            pins.extend(source.direct());
            pins.sort_by_key(|pin| Some(pin) != entry.label_source.as_ref());
            // Without `serve`, a SentencePiece URL is only for labels.
            let served = source.kind != SourceKind::SentencePiece || source.serve;
            let default = single_file
                || entry.label_source.as_ref().is_some_and(|labels| {
                    let key = source.sha256.as_ref().or(source.encoding.as_ref());
                    key.map(String::as_str) == labels.counts_key()
                });
            // A Hub `.model` of an incomplete tokenizer can contain just ranks.
            if entry.complete
                || source
                    .file
                    .as_deref()
                    .is_none_or(|file| file.ends_with(".json"))
            {
                if let Some(hash) = source.sha256 {
                    let fingerprint =
                        self.fingerprints
                            .entry(hash)
                            .or_insert_with(|| Fingerprint {
                                tokenizer: entry.name.clone(),
                                pins: Vec::new(),
                            });
                    if fingerprint.tokenizer != entry.name {
                        return Err(invalid("duplicate tokenizer fingerprint"));
                    }
                    fingerprint.pins.extend_from_slice(&pins);
                }
            }
            let pins: Arc<[LabelSource]> = if served { pins.into() } else { [].into() };
            if default {
                default_sources.extend_from_slice(&pins);
            }
            // Only documented provider aliases inherit the family's default sources.
            // A count match keeps its empty pin list even when the family has an encoder.
            let pins = (source.kind != SourceKind::Provider).then_some(pins);
            for model in source.checkpoints.into_keys().chain(source.models) {
                add(&mut self.models, model, pins.clone(), reason)?;
            }
            for prefix in source.prefixes {
                add(&mut self.prefixes, prefix, pins.clone(), reason)?;
            }
        }
        entry.default_sources = default_sources.into();
        for CountApiManifest {
            provider,
            models,
            mut single_message_overhead,
            gemini_framing,
            ..
        } in manifest.count_api
        {
            if gemini_framing.is_some() && provider != CountProvider::Gemini {
                return Err(invalid("gemini_framing requires the Gemini provider"));
            }
            for model in models {
                if self
                    .models
                    .get(&model)
                    .is_none_or(|target| target.tokenizer != entry.name)
                {
                    return Err(invalid("count_api lists a model this file does not map"));
                }
                let mapped = self
                    .framings
                    .get(&model)
                    .map(|f| u16::try_from(f.per_message + f.reply))
                    .transpose()
                    .map_err(|_| invalid("single-message framing exceeds the snapshot limit"))?;
                let measured = single_message_overhead.remove(&model);
                let first_user = gemini_framing.map(|frame| frame.first_user);
                let mut overheads = [mapped, measured, first_user].into_iter().flatten();
                let single_message_overhead = overheads.next().map(usize::from);
                if overheads.next().is_some() {
                    return Err(invalid(
                        "a model has multiple sources of single-message overhead",
                    ));
                }
                let api = CountApi {
                    provider,
                    single_message_overhead,
                    gemini_framing,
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
        for RawFrameManifest { models, frame } in manifest.raw_frame {
            if models.is_empty()
                || !frame.is_valid()
                || entry
                    .estimator
                    .as_ref()
                    .is_some_and(|p| p.scope == Scope::SingleUserRequest)
            {
                return Err(invalid("invalid raw request framing"));
            }
            for model in models {
                if self
                    .models
                    .get(&model)
                    .is_none_or(|target| target.tokenizer != entry.name)
                    || self.raw_frames.insert(model, frame).is_some()
                {
                    return Err(invalid("unknown or duplicate raw frame model"));
                }
            }
        }
        if self.entries.insert(entry.name.clone(), entry).is_some() {
            return Err(invalid("duplicate tokenizer ID"));
        }
        Ok(())
    }

    /// Point each tokenizer in `[fits]` at the fit it publishes. Only equal counts allow two
    /// tokenizers to share one. Another receiver republishes its donor's weights under its own ID.
    fn assign(&mut self, fits: BTreeMap<String, String>) {
        for (tokenizer, donor) in &fits {
            let counts = self.raw_counts_digest(tokenizer);
            let shared = counts.is_some() && counts == self.raw_counts_digest(donor);
            if let Some(entry) = self.entries.get_mut(tokenizer) {
                entry.estimator = Some(EstimatorPolicy {
                    id: if shared { donor } else { tokenizer }.clone(),
                    scope: Scope::RawText,
                });
            }
        }
        self.fits = fits;
    }

    /// Check every assignment in `[fits]` and the evidence behind it and the config rules.
    pub fn validate(&self) -> Result<()> {
        self.check_config_rules(Path::new(RULES))?;
        let invalid = |tokenizer: &str, reason| Error::InvalidFit {
            tokenizer: tokenizer.to_owned(),
            reason,
        };
        for (id, donor) in &self.fits {
            let Some(entry) = self.get(id) else {
                return Err(invalid(id, "no family file declares this tokenizer"));
            };
            let Some(labels) = &entry.label_source else {
                return Err(invalid(id, "the family file has no label_source"));
            };
            if entry.exclude.is_some() {
                return Err(invalid(id, "the family file excludes this tokenizer"));
            }
            if self.fits.get(donor) != Some(donor) {
                return Err(invalid(id, "the donor has no fit of its own"));
            }
            let Some(key) = labels.counts_key() else {
                continue;
            };
            let Some(counts) = self.raw_counts.get(key) else {
                return Err(invalid(id, "the label source has no count evidence"));
            };
            for (sha, file) in &self.fingerprints {
                if file.tokenizer == *id && self.raw_counts.get(sha) != Some(counts) {
                    return Err(invalid(
                        id,
                        "a pinned file has no evidence of the same raw counts",
                    ));
                }
            }
        }
        for target in self.models.values().chain(self.prefixes.values()) {
            if target.reason == MatchReason::MatchingRawCounts
                && !self.fits.contains_key(&target.tokenizer)
            {
                return Err(invalid(
                    &target.tokenizer,
                    "a count_match source or matching_raw_counts artifact needs a row in [fits]",
                ));
            }
        }
        Ok(())
    }

    /// The tokenizer whose labels trained the weights that `tokenizer` uses.
    pub fn trained_on(&self, tokenizer: &str) -> Option<&CatalogEntry> {
        self.get(self.fits.get(tokenizer)?)
    }

    /// Check each assignment against the independently pinned training data.
    pub fn validate_estimators(&self, registry: &crate::Registry) -> Result<()> {
        self.validate()?;
        for entry in self.entries() {
            let Some(policy) = &entry.estimator else {
                continue;
            };
            let Some(weights) = registry.get(&policy.id) else {
                return Err(Error::Manifest {
                    path: Self::bundled_dir()
                        .join(&entry.kind)
                        .join(format!("{}.toml", entry.name)),
                    reason: "unknown estimator",
                });
            };
            let (family, trained) = match policy.scope {
                Scope::RawText => {
                    let pin = self
                        .trained_on(&policy.id)
                        .and_then(|donor| donor.label_source.as_ref())
                        .and_then(|labels| labels.pin(weights.source.sha256()).ok());
                    // Equal counts let tokenizers of different families share a fit.
                    let owner = self.get(&policy.id).map(CatalogEntry::family);
                    (owner, pin.as_ref() == Some(&weights.source))
                }
                Scope::SingleUserRequest => {
                    let model = weights.request_model();
                    let trained = model.map(|id| id.as_str()) == entry.request_model.as_deref();
                    (Some(entry.family()), trained)
                }
            };
            if !trained || family != Some(weights.family) {
                return Err(Error::Manifest {
                    path: weights.manifest_path(),
                    reason: "estimator family, scope or training source disagrees with catalog",
                });
            }
        }
        Ok(())
    }

    pub fn get(&self, id: &str) -> Option<&CatalogEntry> {
        self.entries.get(id)
    }

    /// The tokenizer that pins a file with this SHA-256.
    pub fn by_fingerprint(&self, digest: &str) -> Option<&CatalogEntry> {
        self.get(&self.fingerprints.get(digest)?.tokenizer)
    }

    /// Every distinct pinned tokenizer file for count verification, including inline pins and mirrors hidden by aliases.
    pub fn tokenizer_files(&self) -> impl Iterator<Item = (&str, &CatalogEntry, &[LabelSource])> {
        self.fingerprints.iter().map(|(sha, file)| {
            (
                sha.as_str(),
                &self.entries[&file.tokenizer],
                file.pins.as_slice(),
            )
        })
    }

    pub fn resolve_text(&self, model: ModelId<'_>) -> Option<ResolvedText<'_>> {
        let model = model.as_str();
        let target = self.models.get(model).or_else(|| {
            crate::boundary::longest_prefix(model, self.prefixes.iter()).map(|(_, target)| target)
        })?;
        self.bind(target, Some(model))
    }

    /// Bind a declared prefix independently of any exact ID with the same spelling.
    pub fn resolve_prefix(&self, prefix: &str) -> Option<ResolvedText<'_>> {
        self.bind(self.prefixes.get(prefix)?, None)
    }

    fn bind<'a>(
        &'a self,
        target: &'a ModelTarget,
        model: Option<&str>,
    ) -> Option<ResolvedText<'a>> {
        let tokenizer = self.get(&target.tokenizer)?;
        Some(ResolvedText {
            tokenizer,
            sources: target
                .checkpoints
                .as_deref()
                .unwrap_or(&tokenizer.default_sources),
            reason: target.reason,
            framing: model.and_then(|id| self.framing(id)),
            api: model.and_then(|id| self.count_api(id)),
            raw_frame: model.and_then(|id| self.raw_frame(id)),
        })
    }

    /// Byte-identical download locations or encoding sources for a model or checkpoint ID.
    pub fn checkpoints(&self, model: &str) -> &[LabelSource] {
        ModelId::new(model)
            .and_then(|id| self.resolve_text(id))
            .map_or(&[], |target| target.sources)
    }

    /// The framing measured for an exact model ID, if any.
    pub fn framing(&self, model: &str) -> Option<Framing> {
        self.framings.get(model).copied()
    }

    /// An exact-ID template can exist even without a provider counting endpoint.
    pub fn raw_frame(&self, model: &str) -> Option<RawFrame> {
        self.raw_frames
            .get(model)
            .copied()
            .or_else(|| self.count_api(model)?.raw_frame())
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
        let resolved = self.resolve_text(model)?;
        let entry = resolved.tokenizer;
        Some(CountSupport {
            exact: entry.complete
                && (!resolved.sources.is_empty()
                    || matches!(entry.label_source, Some(LabelSource::SentencePiece { .. }))),
            estimate: entry
                .estimator
                .as_ref()
                .is_some_and(|policy| estimators.get(&policy.id).is_some()),
            api: resolved.api,
        })
    }

    pub(crate) fn raw_counts_digest(&self, id: &str) -> Option<String> {
        let key = self.get(id)?.label_source.as_ref()?.counts_key()?;
        self.raw_counts.get(key).cloned()
    }

    /// A prefix can select a different encoding from an exact ID of the same name.
    pub fn prefix_allows_exact(&self, prefix: &str) -> bool {
        self.resolve_prefix(prefix)
            .is_some_and(|resolved| resolved.allows_exact())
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

impl EstimatorAssignment for ModelCatalog {
    fn estimator(&self, tokenizer: TokenizerId<'_>) -> Option<EstimatorId<'_>> {
        let policy = self.get(tokenizer.as_str())?.estimator.as_ref()?;
        (policy.scope == Scope::RawText).then_some(EstimatorId(&policy.id))
    }
}

impl ModelResolver<crate::Text> for ModelCatalog {
    fn allows_exact(&self, model: ModelId<'_>) -> bool {
        self.resolve_text(model)
            .is_some_and(|binding| binding.allows_exact())
    }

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
    use std::fs;

    use rstest::{fixture, rstest};

    use super::*;

    #[test]
    fn labels_pin_a_fit_unless_no_rank_or_hub_file_is_known() {
        let catalog = ModelCatalog::read(ModelCatalog::bundled_dir()).unwrap();
        let unpinned: Vec<_> = catalog
            .entries()
            .filter(|entry| {
                let labels = entry.label_source.as_ref();
                labels.is_some_and(|source| source.pin("digest").is_err())
            })
            .map(|entry| entry.id().as_str())
            .collect();
        assert_eq!(unpinned, ["mistral-tekken-v3"]);
        let encoding = "unknown".into();
        assert!(LabelSource::Tiktoken { encoding }.pin("digest").is_err());
    }

    #[test]
    fn every_bundled_measured_family_has_probe_counts() {
        let catalog = ModelCatalog::read(ModelCatalog::bundled_dir()).unwrap();
        for (id, entry) in &catalog.entries {
            // Only measured families have both a complete tokenizer and a label source.
            if entry.complete && entry.label_source.is_some() {
                assert!(
                    catalog.probes.counts.contains_key(id),
                    "missing probe counts for {id}"
                );
            }
        }
    }

    #[test]
    fn fine_tunes_resolve_to_the_base_model_encoder() {
        let catalog = ModelCatalog::read(ModelCatalog::bundled_dir()).unwrap();
        for (model, tokenizer) in [
            ("ft:gpt-4:acme", "cl100k_base"),
            ("ft:gpt-4o:acme", "o200k_base"),
            ("ft:gpt-4.1:acme", "o200k_base"),
            ("ft:gpt-4.1-mini-2025-04-14:acme", "o200k_base"),
            ("ft:gpt-4.1-nano:acme", "o200k_base"),
        ] {
            let id = ModelId::new(model).unwrap();
            assert_eq!(catalog.resolve(id).unwrap().as_str(), tokenizer, "{model}");
            assert!(catalog.allows_exact(id), "{model}");
        }
    }

    #[test]
    fn provider_prefix_inherits_the_default_encoder() {
        let mut catalog = ModelCatalog::read(ModelCatalog::bundled_dir()).unwrap();
        catalog.prefixes.get_mut("gpt-4-").unwrap().checkpoints = None;
        assert!(catalog.allows_exact(ModelId::new("gpt-4-probe").unwrap()));
        assert!(catalog.prefix_allows_exact("gpt-4-"));
    }

    #[test]
    fn prefix_ignores_exact_model_metadata_for_the_same_name() {
        let mut catalog = ModelCatalog::read(ModelCatalog::bundled_dir()).unwrap();
        let model = ModelId::new("claude-sonnet-5-5").unwrap();
        let target = catalog.prefixes.remove("gpt-4-").unwrap();
        catalog.prefixes.insert(model.to_string(), target);

        let exact = catalog.resolve_text(model).unwrap();
        assert!(exact.framing.is_some() && exact.api.is_some());
        let prefix = catalog.resolve_prefix(model.as_str()).unwrap();
        assert_eq!(prefix.tokenizer.id().as_str(), "cl100k_base");
        assert!(prefix.framing.is_none() && prefix.api.is_none());
        assert!(prefix.allows_exact());
    }

    #[test]
    fn request_estimator_must_match_the_tokenizer_family() {
        let mut catalog = ModelCatalog::read(ModelCatalog::bundled_dir()).unwrap();
        let registry = crate::Registry::read(crate::Registry::bundled_dir()).unwrap();
        catalog.entries.get_mut("claude-4.7-5.x").unwrap().kind = "bpe".into();
        assert!(catalog.validate_estimators(&registry).is_err());
    }

    /// The bundled catalog with an edited lock.
    fn with_lock(edit: impl FnOnce(&mut SourceLock)) -> Result<ModelCatalog> {
        let root = ModelCatalog::bundled_dir();
        let mut lock = SourceLock::read(root)?;
        edit(&mut lock);
        ModelCatalog::from_lock(root, lock)
    }

    fn row(lock: &mut SourceLock, tokenizer: &str, donor: &str) {
        lock.fits.insert(tokenizer.into(), donor.into());
    }

    /// Also removes the rows of its dependents, which would be reported first.
    fn remove_fit(lock: &mut SourceLock, tokenizer: &str) {
        lock.fits.retain(|_, donor| donor != tokenizer);
    }

    const QWEN3: &str = "aeb13307a71acd8fe81861d94ad54ab689df773318809eed3cbe794b4492dae4";
    const QWEN3_OTHER_FILE: &str =
        "0327721d51d744a802ba638105e92adf603f1f9cd7ce7b3a3defc7c518c708c1";
    const GEMMA3N: &str = "e26b94de07f4e59fb781f6b68db3cea3f283176f3566568670237297674fae3f";

    #[rstest]
    #[case::undeclared("absent", "no family file", |l: &mut SourceLock| row(l, "absent", "llama3"))]
    #[case::ranks_only("kimi-k2", "no label_source", |l: &mut SourceLock| row(l, "kimi-k2", "llama3"))]
    #[case::request_fit("claude-4.7-5.x", "no label_source", |l: &mut SourceLock| {
        row(l, "claude-4.7-5.x", "claude-4.7-5.x");
    })]
    #[case::chain("llama3.3", "donor has no fit", |l: &mut SourceLock| row(l, "llama3.3", "solar"))]
    #[case::unlisted_donor("llama3.3", "donor has no fit", |l: &mut SourceLock| {
        remove_fit(l, "llama3");
        row(l, "llama3.3", "llama3");
    })]
    #[case::uncounted_labels("qwen3", "label source has no count", |l: &mut SourceLock| {
        l.raw_counts.remove(QWEN3).unwrap();
    })]
    #[case::uncounted_file("qwen3", "pinned file", |l: &mut SourceLock| {
        l.raw_counts.remove(QWEN3_OTHER_FILE).unwrap();
    })]
    #[case::other_counts("qwen3", "pinned file", |l: &mut SourceLock| {
        l.raw_counts.insert(QWEN3_OTHER_FILE.into(), "0".repeat(64)).unwrap();
    })]
    #[case::uncounted_sentencepiece_file("gemma3-sp", "pinned file", |l: &mut SourceLock| {
        l.raw_counts.remove(GEMMA3N).unwrap();
    })]
    #[case::count_match("o200k_base", "needs a row in [fits]", |l: &mut SourceLock| {
        remove_fit(l, "o200k_base");
    })]
    #[case::matched_artifact("bert-cased", "needs a row in [fits]", |l: &mut SourceLock| {
        let artifact = l.artifact.iter_mut().find(|a| a.tokenizer == "bert-cased");
        artifact.unwrap().reason = MatchReason::MatchingRawCounts;
        remove_fit(l, "bert-cased");
    })]
    fn fits_need_a_donor_and_count_evidence(
        #[case] tokenizer: &str,
        #[case] reason: &str,
        #[case] edit: fn(&mut SourceLock),
    ) {
        let error = with_lock(edit).unwrap_err().to_string();
        assert!(error.contains(&format!("fit of {tokenizer}: ")), "{error}");
        assert!(error.contains(reason), "{error}");
    }

    #[test]
    fn a_duplicate_model_id_names_both_tokenizers() {
        let family = r#"evidence = "documented"
[[source]]
kind = "provider"
reference = "https://example.com"
models = ["model-1"]
"#;
        let families = ["bpe/a.toml", "bpe/b.toml"].map(|path| (path.into(), family.into()));
        let error = ModelCatalog::parse("".as_ref(), &families.into(), Default::default());
        assert_eq!(
            error.unwrap_err().to_string(),
            "bpe/b.toml: model ID or prefix \"model-1\" is already declared for a"
        );
    }

    #[test]
    fn a_locked_artifact_needs_a_family_file() {
        let error = with_lock(|lock| lock.artifact[0].tokenizer = "absent".into()).unwrap_err();
        assert!(
            error.to_string().contains("missing tokenizer family"),
            "{error}"
        );
    }

    #[test]
    fn only_equal_counts_share_a_published_fit() {
        let policy = |catalog: &ModelCatalog, id: &str| {
            let entry = catalog.get(id).unwrap();
            entry.estimator_id().unwrap().to_string()
        };
        let catalog = ModelCatalog::read(ModelCatalog::bundled_dir()).unwrap();
        assert_eq!(policy(&catalog, "llama3.3"), "llama3");
        assert_eq!(catalog.trained_on("llama3.3").unwrap().name, "llama3");
        assert_eq!(policy(&catalog, "gemma3-sp"), "gemma3-sp");
        assert_eq!(catalog.trained_on("gemma3-sp").unwrap().name, "gemma4-json");
        assert!(catalog.trained_on("kimi-k2").is_none());

        // Different counts, and hosted counts, which have no digest to compare.
        for (id, donor) in [("qwen3", "llama3"), ("grok-4.7", "grok-4.20")] {
            let catalog = with_lock(|lock| {
                remove_fit(lock, id);
                row(lock, id, donor);
            })
            .unwrap();
            assert_eq!(policy(&catalog, id), id);
            assert_eq!(catalog.trained_on(id).unwrap().name, donor);
            // The registry still holds the weights of the tokenizer's own labels.
            let registry = crate::Registry::read(crate::Registry::bundled_dir()).unwrap();
            assert!(catalog.validate_estimators(&registry).is_err());
        }
    }

    #[rstest]
    #[case::unchanged("llama3", |m: &str| m.to_owned(), true)]
    #[case::hub_file("llama3", |m: &str| m.replace("sha256 = \"7", "sha256 = \"8"), false)]
    #[case::rank_file("o200k_base", |m: &str| m.replace("sha256 = \"4", "sha256 = \"5"), false)]
    #[case::hosted_model("grok-4.7", |m: &str| m.replace("\"grok-4.7\"", "\"grok-4.6\""), false)]
    #[case::family("llama3", |m: &str| m.replace("\"bpe\"", "\"unigram\""), false)]
    #[case::rank_file_family("o200k_base", |m: &str| m.replace("\"bpe\"", "\"unigram\""), false)]
    #[case::request_model("claude-4.7-5.x", |m: &str| m.replace("sonnet-5-5", "opus-5-5"), false)]
    fn weights_must_be_trained_on_the_assigned_labels(
        #[case] id: &str,
        #[case] edit: fn(&str) -> String,
        #[case] valid: bool,
    ) {
        let bundled = crate::Registry::read(crate::Registry::bundled_dir()).unwrap();
        let manifests: Vec<_> = bundled
            .entries()
            .iter()
            .map(|entry| {
                let text = fs::read_to_string(entry.manifest_path()).unwrap();
                let edited = entry.id().as_str() == id;
                (entry.id().as_str(), if edited { edit(&text) } else { text })
            })
            .collect();
        let manifests: Vec<_> = manifests.iter().map(|(id, m)| (*id, &**m)).collect();
        let registry = crate::Registry::from_manifests(&manifests).unwrap();
        let catalog = ModelCatalog::read(ModelCatalog::bundled_dir()).unwrap();
        assert_eq!(catalog.validate_estimators(&registry).is_ok(), valid);
    }

    #[test]
    fn equal_counts_share_a_fit_across_algorithms() {
        let mut catalog = ModelCatalog::read(ModelCatalog::bundled_dir()).unwrap();
        catalog.entries.get_mut("muse-glimmer").unwrap().kind = "unigram".into();
        let registry = crate::Registry::read(crate::Registry::bundled_dir()).unwrap();
        catalog.validate_estimators(&registry).unwrap();
    }

    #[test]
    fn pinned_files_identify_complete_tokenizers_and_mirror_their_labels() {
        let catalog = ModelCatalog::read(ModelCatalog::bundled_dir()).unwrap();
        let identify = |sha| catalog.by_fingerprint(sha).map(|entry| entry.id().as_str());
        assert_eq!(identify(QWEN3_OTHER_FILE), Some("qwen3"));
        assert_eq!(identify(GEMMA3N), Some("gemma3-sp"));
        let llama = "9e556afd44213b6bd1be2b850ebbbd98f5481437a8021afaf58ee7fb1818d347";
        assert_eq!(identify(llama), Some("llama-sp"));
        // Kimi's `.model` file holds only ranks.
        let kimi = "b6c497a7469b33ced9c38afb1ad6e47f03f5e5dc05f15930799210ec050c5103";
        assert_eq!(identify(kimi), None);

        let entry = catalog.get("devstral-small-2505").unwrap();
        assert_eq!(entry.default_sources.len(), 2);
        assert_eq!(Some(&entry.default_sources[0]), entry.label_source.as_ref());
        // Labels alone do not serve a SentencePiece file.
        assert!(catalog.get("gemma3-sp").unwrap().default_sources.is_empty());
    }

    #[test]
    fn renamed_checkpoint_json_requires_reuse_evidence() {
        let dir = tempfile::tempdir().unwrap();
        let family = "bpe/cl100k_base.toml";
        let mut manifest = fs::read_to_string(ModelCatalog::bundled_dir().join(family)).unwrap();
        let sha256 = "b".repeat(64);
        manifest.push_str(&format!(
            r#"
[[source]]
kind = "huggingface"
file = "custom/v2.json"
sha256 = "{sha256}"
[source.checkpoints]
"org/alternate" = "{}"
"#,
            "a".repeat(40)
        ));
        fs::create_dir(dir.path().join("bpe")).unwrap();
        fs::write(dir.path().join(family), manifest).unwrap();
        let mut lock = SourceLock::default();
        row(&mut lock, "cl100k_base", "cl100k_base");
        let counts = "c".repeat(64);
        lock.raw_counts.insert("cl100k_base".into(), counts.clone());
        assert!(matches!(
            ModelCatalog::from_lock(dir.path(), lock.clone()),
            Err(Error::InvalidFit { .. })
        ));
        lock.raw_counts.insert(sha256, counts);
        ModelCatalog::from_lock(dir.path(), lock).unwrap();
    }

    #[test]
    fn shadowing_training_ids_preserves_pins_and_framing() {
        let catalog = ModelCatalog::read(ModelCatalog::bundled_dir()).unwrap();
        let model = "claude-sonnet-5-5";
        let registry = crate::Registry::read(crate::Registry::bundled_dir()).unwrap();
        let baseline = registry.get(model).unwrap().trained_frame().unwrap();
        let file = tempfile::NamedTempFile::new().unwrap();
        fs::write(
            file.path(),
            r#"[[source]]
kind="alias"
models=["claude-sonnet-5-5","NousResearch/Meta-Llama-3.1-8B"]
tokenizer="cl100k_base"
"#,
        )
        .unwrap();
        let catalog = catalog.with_sources(file.path()).unwrap();
        assert_eq!(catalog.framing(model), None);
        assert_eq!((baseline.0.per_message, baseline.0.reply), (2, 6));
        catalog.validate_estimators(&registry).unwrap();
    }

    #[test]
    fn checkpoint_rules_require_consistent_metadata_and_raw_counts() {
        let catalog = ModelCatalog::read(ModelCatalog::bundled_dir()).unwrap();
        let counts = &catalog.probes.counts["llama3"];
        let config = Some(("llama", 128256));
        let bases = ["meta-llama/Llama-3.1-8B".to_owned()];
        let identify = |bases: &[String], config: Option<(&str, usize)>| {
            catalog.match_checkpoint(bases, config, TokenizerFamily::Bpe, counts)
        };
        let (entry, reason) = identify(&bases, None).unwrap();
        assert_eq!(reason, MatchReason::BaseModel);
        assert_eq!(entry.estimator.as_ref().unwrap().id, "llama3");
        assert_eq!(identify(&[], config).unwrap().1, MatchReason::ModelConfig);
        assert!(identify(&[], Some(("llama", 32000))).is_none());
        assert!(identify(&bases, Some(("bert", 30522))).is_none());
        assert!(identify(&[bases[0].clone(), "Qwen/Qwen3-8B".into()], None).is_none());
        assert!(catalog
            .match_checkpoint(&bases, config, TokenizerFamily::Unigram, counts)
            .is_none());
        let mut changed = counts.clone();
        changed[0] += 1;
        assert!(catalog
            .match_checkpoint(&bases, config, TokenizerFamily::Bpe, &changed)
            .is_none());
    }

    #[test]
    fn aliases_override_local_and_remote_ids_without_copying_provider_metadata() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("private.toml");
        fs::write(
            &path,
            r#"[[source]]
kind="alias"
models=["claude-sonnet-5-5","acme/chat","NousResearch/Meta-Llama-3.1-8B"]
tokenizer="cl100k_base"

[[source]]
kind="alias"
models=["acme/llama"]
tokenizer="llama3.3"
"#,
        )
        .unwrap();
        let catalog = ModelCatalog::read(ModelCatalog::bundled_dir())
            .unwrap()
            .with_sources(&path)
            .unwrap();
        for id in ["claude-sonnet-5-5", "acme/chat"] {
            let result = catalog.resolve_text(ModelId::new(id).unwrap()).unwrap();
            assert_eq!(result.tokenizer.id().as_str(), "cl100k_base");
            assert!(result.framing.is_none() && result.api.is_none());
        }
        assert_eq!(
            catalog.checkpoints("acme/llama"),
            catalog.checkpoints("meta-llama/Llama-3.3-70B-Instruct")
        );
        assert!(matches!(
            catalog.checkpoints("acme/llama").first(),
            Some(LabelSource::HuggingFace { .. })
        ));
        assert!(matches!(
            catalog.get("llama3").unwrap().default_sources.first(),
            Some(LabelSource::HuggingFace { .. })
        ));
        assert!(catalog
            .resolve_text(ModelId::new("gpt-5-labs/chat").unwrap())
            .is_none());
        assert!(catalog
            .resolve_text(ModelId::new("gpt-4o").unwrap())
            .is_some());
    }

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
[[source]]
kind = 'tiktoken'
encoding = "{id}"
prefixes = ["{prefix}"]
"#
            );
            fs::write(kind.join(format!("{id}.toml")), manifest).unwrap();
        }
        fs::write(
            kind.join("known.toml"),
            "evidence = 'documented'\n[[source]]\nkind = 'provider'\nreference = 'https://example.com'\nmodels = ['test-v2-special']",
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
        let header = "evidence = 'measured'\nlabel_source = 'org/model'\n";
        let pin = format!(
            r#"
[[source]]
kind = 'huggingface'
file = "tokenizer.json"
sha256 = "{}"
[source.checkpoints]
"org/model" = "{}"
"#,
            "b".repeat(64),
            "c".repeat(40)
        );
        fs::write(&file, header).unwrap();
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
        for (digest, valid) in [("a".repeat(64), true), ("g".repeat(64), false)] {
            let legacy = format!("{header}text_counts_sha256 = '{digest}'\n{pin}");
            fs::write(&file, legacy).unwrap();
            assert_eq!(ModelCatalog::read(dir.path()).is_ok(), valid);
        }
    }

    #[rstest]
    fn a_checkpoint_cannot_resolve_to_two_tokenizers(bpe_dir: (tempfile::TempDir, PathBuf)) {
        let (dir, bpe) = bpe_dir;
        let mapping = "evidence = 'documented'\n[[source]]\nkind = 'provider'\nreference = 'https://example.com'\nmodels = ['org/name']";
        fs::write(bpe.join("a.toml"), mapping).unwrap();
        fs::write(
            bpe.join("b.toml"),
            format!(
                "evidence = 'file'\n[[source]]\nkind = 'huggingface'\n[source.checkpoints]\n'org/name' = '{}'",
                "a".repeat(40)
            ),
        )
        .unwrap();
        assert!(ModelCatalog::read(dir.path()).is_err());
    }

    #[rstest]
    #[case::valid("", true)]
    #[case::prefix("prefixes = ['future-']", false)]
    #[case::encoder("encoding = 'sample'", false)]
    fn count_matches_require_explicit_models_and_a_fit(
        bpe_dir: (tempfile::TempDir, PathBuf),
        #[case] fields: &str,
        #[case] valid: bool,
    ) {
        let (dir, bpe) = bpe_dir;
        let manifest = format!(
            "evidence = 'measured'
label_source = 'sample'
[[source]]
kind = 'tiktoken'
encoding = 'sample'
[[source]]
kind = 'count_match'
reference = 'https://example.com'
models = ['m']
{fields}
"
        );
        fs::write(bpe.join("sample.toml"), manifest).unwrap();
        assert!(ModelCatalog::read(dir.path()).is_err());
        assert_eq!(
            ModelCatalog::from_lock(dir.path(), sample_fit()).is_ok(),
            valid
        );
    }

    /// A lock that gives the tiktoken encoding `sample` a fit of its own.
    fn sample_fit() -> SourceLock {
        let mut lock = SourceLock::default();
        row(&mut lock, "sample", "sample");
        lock.raw_counts.insert("sample".into(), "c".repeat(64));
        lock
    }

    #[rstest]
    #[case::no_fit(
        "label_source = 'sample'\nexclude = 'reason'",
        SourceLock::default(),
        None
    )]
    #[case::fit(
        "label_source = 'sample'\nexclude = 'reason'",
        sample_fit(),
        Some("excludes")
    )]
    #[case::no_reason(
        "label_source = 'sample'\nexclude = ' '",
        SourceLock::default(),
        Some("exclude requires a reason")
    )]
    #[case::no_labels(
        "exclude = 'reason'",
        SourceLock::default(),
        Some("exclude requires a reason")
    )]
    fn an_excluded_tokenizer_has_labels_a_reason_and_no_fit(
        bpe_dir: (tempfile::TempDir, PathBuf),
        #[case] fields: &str,
        #[case] lock: SourceLock,
        #[case] error: Option<&str>,
    ) {
        let (dir, bpe) = bpe_dir;
        let evidence = if fields.contains("label_source") {
            "measured"
        } else {
            "documented"
        };
        let manifest = format!(
            "evidence = '{evidence}'\n{fields}\n[[source]]\nkind = 'tiktoken'\nencoding = 'sample'"
        );
        fs::write(bpe.join("sample.toml"), manifest).unwrap();
        match (ModelCatalog::from_lock(dir.path(), lock), error) {
            (Ok(catalog), None) => {
                let entry = catalog.get("sample").unwrap();
                assert_eq!(entry.exclude.as_deref(), Some("reason"));
                assert!(entry.estimator.is_none());
            }
            (Err(actual), Some(expected)) => {
                assert!(actual.to_string().contains(expected), "{actual}");
            }
            (result, _) => panic!("{result:?}"),
        }
    }

    const REQUEST: &str = "evidence = 'documented'
[[source]]
kind = 'provider'
reference = 'https://example.com'
models = ['m']
[estimator]
id = 'sample'
scope = 'single_user_request'
train_on = 'm'
";

    #[rstest]
    #[case::request("", "", None)]
    #[case::raw_text(
        "'single_user_request'",
        "'raw_text'",
        Some("[fits] in sources.lock.toml")
    )]
    #[case::with_labels(
        "'documented'",
        "'provider_counts'\nlabel_source = 'm'",
        Some("no raw-text labels")
    )]
    #[case::unlisted_model(
        "train_on = 'm'",
        "train_on = 'other'",
        Some("explicit provider model")
    )]
    #[case::other_source(
        "[estimator]",
        "[[source]]\nkind = 'tiktoken'\nencoding = 'sample'\n[estimator]",
        Some("explicit provider model")
    )]
    fn family_files_declare_only_request_estimators(
        bpe_dir: (tempfile::TempDir, PathBuf),
        #[case] from: &str,
        #[case] to: &str,
        #[case] error: Option<&str>,
    ) {
        let (dir, bpe) = bpe_dir;
        fs::write(bpe.join("sample.toml"), REQUEST.replace(from, to)).unwrap();
        let result = ModelCatalog::read(dir.path()).map_err(|error| error.to_string());
        match error {
            Some(expected) => assert!(result.unwrap_err().contains(expected)),
            None => assert!(result.unwrap().get("sample").unwrap().estimator.is_some()),
        }
    }

    #[rstest]
    #[case::listed(|_: &mut Manifest| (), true)]
    #[case::unlisted(|m: &mut Manifest| m.source[0].models.clear(), false)]
    #[case::framed(|m: &mut Manifest| m.source[0].framing = Some(Framing::NONE), false)]
    #[case::other_source(|m: &mut Manifest| m.source[1].kind = SourceKind::Tiktoken, false)]
    fn hosted_labels_come_from_a_listed_unframed_provider_model(
        #[case] edit: fn(&mut Manifest),
        #[case] valid: bool,
    ) {
        let text = "evidence = 'provider_counts'
label_source = 'm'
source = [{ kind = 'provider', models = ['m'] }, { kind = 'provider', models = ['n'] }]
";
        let mut manifest: Manifest = toml::from_str(text).unwrap();
        edit(&mut manifest);
        let path = Path::new("unknown/sample.toml");
        match manifest.source(path) {
            Ok(labels) => {
                assert!(valid);
                let model = "m".into();
                assert_eq!(labels, Some(LabelSource::RawTextCounts { model }));
            }
            Err(error) => {
                assert!(!valid && error.to_string().contains("unframed"), "{error}");
            }
        }
    }

    const API: &str = "evidence = 'documented'
[[source]]
kind = 'provider'
reference = 'https://example.com'
models = ['m']
[[count_api]]
provider = 'openai'
reference = 'https://example.com'
";

    #[rstest]
    fn misspelled_family_directory_is_rejected(bpe_dir: (tempfile::TempDir, PathBuf)) {
        let (dir, bpe) = bpe_dir;
        fs::write(bpe.join("a.toml"), format!("{API}models = ['m']")).unwrap();
        fs::rename(bpe, dir.path().join("bep")).unwrap();
        assert!(matches!(
            ModelCatalog::read(dir.path()),
            Err(Error::UnknownFamily(name)) if name == "bep"
        ));
    }

    #[test]
    fn single_message_framing_must_fit_the_snapshot() {
        let mut manifest: Manifest = toml::from_str(&format!("{API}models = ['m']")).unwrap();
        manifest.source[0].framing = Some(Framing {
            per_message: Framing::MAX_FIELD,
            reply: 1,
            ..Framing::NONE
        });
        let path = Path::new("bpe/test.toml");
        assert!(matches!(
            ModelCatalog::default().insert(path, manifest, vec![]),
            Err(Error::Manifest { path: file, reason: "single-message framing exceeds the snapshot limit" }) if file == path
        ));
    }

    #[test]
    fn gemini_frames_match_count_tokens_with_one_hello_per_turn() {
        use crate::GeminiRole::{self, Model, User};
        let catalog = ModelCatalog::read(ModelCatalog::bundled_dir()).unwrap();
        let cases: &[(&[GeminiRole], bool, usize, usize)] = &[
            // Roles, system "Hello", Gemini 4 / Helium total, Flash total.
            (&[User], false, 35, 2),
            (&[Model], false, 31, 2),
            (&[User, User], false, 36, 4),
            (&[User, Model], false, 37, 4),
            (&[Model, User], false, 41, 4),
            (&[Model, Model], false, 32, 4),
            (&[User, Model, User], false, 47, 6),
            (&[User, Model, User, Model, User], false, 59, 10),
            (&[User], true, 41, 3),
            (&[Model], true, 37, 3),
            (&[User, Model, User], true, 53, 7),
        ];
        for model in [
            "gemini-4-carbon",
            "gemini-4-neon",
            "gemini-4-hydrogen",
            "gemini-4-helium",
            "gemini-helium",
            "gemini-3.5-flash-lite",
            "gemini-3.6-flash",
            "gemini-3.7-flash",
            "gemini-3.8-flash",
        ] {
            let api = catalog.count_api(model).unwrap();
            let frame = api.gemini_framing.unwrap();
            assert_eq!(api.single_message_overhead, frame.overhead([User], false));
            assert_eq!(frame.overhead([], true), None);
            for &(roles, system, helium, flash) in cases {
                let expected = if model.starts_with("gemini-3.") {
                    flash
                } else {
                    helium
                };
                let text = roles.len() + usize::from(system);
                assert_eq!(
                    frame.overhead(roles.iter().copied(), system),
                    Some(expected - text),
                    "{model} {roles:?}"
                );
            }
        }
    }

    #[rstest]
    #[case::uncalibrated("models = ['m']", Some(None))]
    #[case::maximum_overhead(
        "models = ['m']\n[count_api.single_message_overhead]\nm = 65535",
        Some(Some(65535))
    )]
    #[case::oversized_overhead(
        "models = ['m']\n[count_api.single_message_overhead]\nm = 65536",
        None
    )]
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
            gemini_framing: None,
        });
        assert_eq!(api, expected);
    }

    #[rstest]
    #[case::manifest("evidense = 'file'\n[[source]]\nkind = 'tiktoken'\nprefixes = ['a-']")]
    #[case::variant("[[source]]\nkind = 'tiktoken'\nprefixs = ['a-']")]
    #[case::mapping("[[source]]\nkind = 'provider'\nreference = 'https://example.com'\nmodels = ['a']\nnotes = ''")]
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
    #[case::pixtral_alias("pixtral-large-latest", true, true, None)]
    #[case::hosted_raw_counts("grok-4.20-non-reasoning", false, true, None)]
    #[case::hosted_raw_alias("grok-build-latest", false, true, None)]
    #[case::checkpoint_and_estimator("Qwen/Qwen3-8B", true, true, None)]
    #[case::shared_estimator("gemini-2.5-pro", true, true, None)]
    #[case::cohere_direct("command-a-03-2025", true, true, None)]
    #[case::cohere_shared_fit("embed-v4.0", true, true, None)]
    #[case::cohere_image_only("embed-english-v3.0-image", false, false, None)]
    #[case::ranks_only("moonshotai/Kimi-K2-Instruct", false, false, None)]
    #[case::estimator_and_api("claude-sonnet-5-5", false, true, Some((CountProvider::Anthropic, Some(8))))]
    #[case::api("claude-sonnet-4-6", false, false, Some((CountProvider::Anthropic, Some(7))))]
    #[case::codestral("codestral-2508", false, false, Some((CountProvider::Mistral, Some(3))))]
    #[case::codestral_alias("mistral-code-fim-latest", false, false, Some((CountProvider::Mistral, Some(3))))]
    #[case::mistral_medium_alias("mistral-medium-3.5", true, true, Some((CountProvider::Mistral, Some(15))))]
    #[case::gemini4("gemini-4-carbon", false, false, Some((CountProvider::Gemini, Some(34))))]
    #[case::gemini3("gemini-3.8-flash", false, false, Some((CountProvider::Gemini, Some(1))))]
    #[case::openai_api("gpt-6.3-astra", false, true, Some((CountProvider::OpenAi, Some(6))))]
    #[case::openai_healthcare("gpt-6.1-terra-healthcare", false, true, Some((CountProvider::OpenAi, Some(6))))]
    #[case::nothing("amazon.nova-2-lite-v1:0", false, false, None)]
    fn resolved_text_of_bundled_models(
        #[case] model: &str,
        #[case] exact: bool,
        #[case] estimate: bool,
        #[case] api: Option<(CountProvider, Option<usize>)>,
    ) {
        let catalog = ModelCatalog::read(ModelCatalog::bundled_dir()).unwrap();
        let estimators = crate::Registry::read(crate::Registry::bundled_dir()).unwrap();
        let support = |model| catalog.count_support(ModelId::new(model).unwrap(), &estimators);
        let resolved = catalog.resolve_text(ModelId::new(model).unwrap()).unwrap();
        assert_eq!(resolved.tokenizer.estimator.is_some(), estimate);
        assert_eq!(
            resolved
                .api
                .map(|api| (api.provider, api.single_message_overhead)),
            api
        );
        assert_eq!(
            support(model),
            Some(CountSupport {
                exact,
                estimate,
                api: resolved.api
            })
        );
        assert_eq!(support("no-such-model"), None);
    }
}
