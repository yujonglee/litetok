use std::{
    fs,
    path::{Path, PathBuf},
};

use serde::{de::Error as _, Deserialize, Deserializer, Serialize};
use strum::IntoStaticStr;

use crate::{snapshot::hex, Error, ModelId, Result, TokenizerFamily, TokenizerId};

/// The pinned inputs needed to reproduce the tokenizer's labels.
#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
#[serde(tag = "type", rename_all = "lowercase", deny_unknown_fields)]
pub enum Source {
    /// Raw text tokenized by a hosted model, pinned to a frozen corpus label file.
    #[serde(rename = "raw_text_counts")]
    RawTextCounts {
        model: String,
        #[serde(deserialize_with = "sha256")]
        sha256: String,
    },
    /// Provider-reported input token counts for single user messages, in a label file beside
    /// the manifest.
    #[serde(rename = "single_user_counts")]
    SingleUserCounts {
        /// Provider model that produced the labels. Older manifests used the folder name.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        model: Option<String>,
        trained: crate::TrainedFrame,
        /// SHA-256 of the label file, in lowercase hex.
        #[serde(deserialize_with = "sha256")]
        sha256: String,
    },
    /// A tiktoken rank file.
    Tiktoken {
        /// The encoding name, such as `o200k_base`.
        #[serde(deserialize_with = "nonempty")]
        encoding: String,
        /// Where the rank file is downloaded from.
        #[serde(deserialize_with = "nonempty")]
        url: String,
        /// SHA-256 of the rank file, in lowercase hex.
        #[serde(deserialize_with = "sha256")]
        sha256: String,
    },
    /// A Hugging Face tokenizer JSON distributed directly by its provider.
    #[serde(rename = "tokenizer_json")]
    TokenizerJson {
        #[serde(deserialize_with = "nonempty")]
        url: String,
        #[serde(deserialize_with = "sha256")]
        sha256: String,
    },
    /// A SentencePiece model file.
    SentencePiece {
        #[serde(deserialize_with = "nonempty")]
        url: String,
        #[serde(deserialize_with = "sha256")]
        sha256: String,
    },
    /// A file in a Hugging Face repository, pinned to a commit.
    HuggingFace {
        /// The repository, as `owner/name`.
        #[serde(deserialize_with = "nonempty")]
        repo: String,
        /// The commit the file is read at.
        #[serde(deserialize_with = "nonempty")]
        revision: String,
        /// The file's path in the repository, such as `tokenizer.json`.
        #[serde(deserialize_with = "nonempty")]
        file: String,
        /// SHA-256 of the file, in lowercase hex.
        #[serde(deserialize_with = "sha256")]
        sha256: String,
    },
}

impl Source {
    /// The pin of the file that defines this entry's labels.
    pub fn sha256(&self) -> &str {
        match self {
            Self::RawTextCounts { sha256, .. }
            | Self::SingleUserCounts { sha256, .. }
            | Self::TokenizerJson { sha256, .. }
            | Self::SentencePiece { sha256, .. }
            | Self::Tiktoken { sha256, .. }
            | Self::HuggingFace { sha256, .. } => sha256,
        }
    }
}

fn nonempty<'de, D: Deserializer<'de>>(deserializer: D) -> std::result::Result<String, D::Error> {
    let value = String::deserialize(deserializer)?;
    if value.is_empty() {
        return Err(D::Error::custom("expected a non-empty string"));
    }
    Ok(value)
}

fn sha256<'de, D: Deserializer<'de>>(deserializer: D) -> std::result::Result<String, D::Error> {
    let value = String::deserialize(deserializer)?;
    if !hex(&value, 64) {
        return Err(D::Error::custom("expected 64 lowercase hex digits"));
    }
    Ok(value)
}

#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
enum Backend {
    Specialized,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Manifest {
    family: Option<TokenizerFamily>,
    backend: Option<Backend>,
    source: Source,
}

/// A validated registry directory. Its name supplies the tokenizer ID.
pub struct Entry {
    name: String,
    dir: PathBuf,
    /// The segmentation algorithm the manifest declares.
    pub family: TokenizerFamily,
    /// The pinned source of its labels.
    pub source: Source,
}

impl Entry {
    /// The tokenizer ID: the directory's name.
    pub fn id(&self) -> TokenizerId<'_> {
        TokenizerId(&self.name)
    }

    /// The provider model whose single-user-message counts were measured, for a
    /// [`Source::SingleUserCounts`] entry.
    pub fn request_model(&self) -> Option<ModelId<'_>> {
        match &self.source {
            Source::SingleUserCounts { model, .. } => {
                Some(ModelId(model.as_deref().unwrap_or(&self.name)))
            }
            _ => None,
        }
    }

    pub fn trained_frame(&self) -> Option<crate::TrainedFrame> {
        match self.source {
            Source::SingleUserCounts { trained, .. } => Some(trained),
            _ => None,
        }
    }

    /// The manifest of this fit.
    pub fn manifest_path(&self) -> PathBuf {
        self.dir.join(MANIFEST)
    }

    /// Where the trainer writes this tokenizer's model.
    pub fn generated_dir(&self) -> PathBuf {
        self.dir.join(GENERATED_DIR)
    }

    /// The generated linear-model weights file.
    pub fn model_path(&self) -> PathBuf {
        self.generated_dir().join(GeneratedFile::Model.into_str())
    }

    /// [`Self::parse_weights`] of the generated weights file.
    pub fn read_weights<const N: usize>(
        &self,
        contract: &str,
        names: &[&str; N],
    ) -> std::result::Result<[f32; N], String> {
        let text = fs::read_to_string(self.model_path()).map_err(|e| e.to_string())?;
        self.parse_weights(&text, contract, names)
    }

    /// Verify a generated fit against the pinned training source and the
    /// caller's feature contract, then return coefficients in scoring order.
    pub fn parse_weights<const N: usize>(
        &self,
        text: &str,
        contract: &str,
        names: &[&str; N],
    ) -> std::result::Result<[f32; N], String> {
        #[derive(Deserialize)]
        #[serde(deny_unknown_fields)]
        struct ModelFile {
            contract: String,
            source_sha256: String,
            training_model: Option<String>,
            trained: Option<crate::TrainedFrame>,
            weights: toml::Table,
        }

        let file: ModelFile = toml::from_str(text).map_err(|e| e.to_string())?;
        if file.contract != contract
            || file.source_sha256 != self.source.sha256()
            || file.training_model.as_deref() != self.request_model().map(|model| model.as_str())
            || file.trained != self.trained_frame()
            || file.trained.is_some_and(|frame| !frame.0.is_valid())
        {
            return Err("contract or training source changed, retrain the estimator".into());
        }
        if file.weights.len() != N {
            return Err(format!("expected {N} weights"));
        }
        let mut weights = [0.0; N];
        for (weight, name) in weights.iter_mut().zip(names) {
            let value = file
                .weights
                .get(*name)
                .and_then(toml::Value::as_float)
                .ok_or_else(|| format!("missing float weight {name}"))?;
            if !value.is_finite() || (value as f32) as f64 != value {
                return Err(format!("weight {name} must be a finite f32-exact float"));
            }
            *weight = value as f32;
        }
        Ok(weights)
    }

    /// The generated golden-output regression file.
    pub fn golden_path(&self) -> PathBuf {
        self.generated_dir().join(GeneratedFile::Golden.into_str())
    }

    /// The generated training evaluation report.
    pub fn report_path(&self) -> PathBuf {
        self.generated_dir().join(GeneratedFile::Report.into_str())
    }
}

/// The manifest in each tokenizer's directory. The trainer writes it for raw-text fits.
pub const MANIFEST: &str = "tokenizer.toml";
/// The directory of trainer output in each tokenizer's directory, holding each [`GeneratedFile`].
pub const GENERATED_DIR: &str = "generated";
/// A file the trainer generates for each tokenizer. [`Self::into_str`] is its name.
#[derive(Clone, Copy, Debug, Eq, IntoStaticStr, PartialEq)]
#[strum(const_into_str)]
pub enum GeneratedFile {
    #[strum(serialize = "model.toml")]
    Model,
    #[strum(serialize = "golden.toml")]
    Golden,
    #[strum(serialize = "report.json")]
    Report,
}
/// The label file of a [`Source::SingleUserCounts`] entry, next to its manifest.
pub const COUNTS: &str = "counts.json";

/// A snapshot of the registered tokenizers, sorted by ID.
pub struct Registry {
    entries: Vec<Entry>,
}

impl Registry {
    /// The registry shipped with this crate: one directory per tokenizer.
    pub fn bundled_dir() -> &'static Path {
        Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/tokenizers"))
    }

    /// Reads `<dir>/<id>/tokenizer.toml` for every subdirectory.
    pub fn read(dir: &Path) -> Result<Self> {
        let io = |source| Error::Io {
            path: dir.to_owned(),
            source,
        };
        let mut manifests = Vec::new();
        for item in fs::read_dir(dir).map_err(io)? {
            let entry_dir = item.map_err(io)?.path();
            if !entry_dir.is_dir() {
                continue;
            }
            let path = entry_dir.join(MANIFEST);
            let text = fs::read_to_string(&path).map_err(|source| Error::Io {
                path: path.clone(),
                source,
            })?;
            manifests.push((entry_dir, text));
        }
        Self::parse(manifests)
    }

    /// Validate the training pins embedded by the runtime without reading its build directory.
    pub fn from_manifests(manifests: &[(&str, &str)]) -> Result<Self> {
        Self::parse(
            manifests
                .iter()
                .map(|(id, text)| (PathBuf::from(id), *text)),
        )
    }

    fn parse(manifests: impl IntoIterator<Item = (PathBuf, impl AsRef<str>)>) -> Result<Self> {
        let mut entries = Vec::new();
        for (entry_dir, text) in manifests {
            let path = entry_dir.join(MANIFEST);
            let id = entry_dir
                .file_name()
                .and_then(|s| s.to_str())
                .and_then(TokenizerId::new)
                .ok_or_else(|| Error::InvalidId {
                    path: entry_dir.clone(),
                })?;
            let manifest: Manifest =
                toml::from_str(text.as_ref()).map_err(|source| Error::Toml {
                    path: path.clone(),
                    source,
                })?;
            // The original specialized backend accepted byte-aligned BPE tokenizers only.
            let invalid = |reason| Error::Manifest {
                path: path.clone(),
                reason,
            };
            let family = match (manifest.family, manifest.backend) {
                (Some(family), None) => family,
                (None, Some(Backend::Specialized)) => TokenizerFamily::Bpe,
                (None, None) => return Err(invalid("missing tokenizer family")),
                (Some(_), Some(_)) => {
                    return Err(invalid("specify family or legacy backend, not both"))
                }
            };
            if let Source::RawTextCounts { model, .. }
            | Source::SingleUserCounts {
                model: Some(model), ..
            } = &manifest.source
            {
                if ModelId::new(model).is_none() {
                    return Err(invalid("invalid provider model ID"));
                }
            }
            entries.push(Entry {
                family,
                name: id.as_str().to_owned(),
                dir: entry_dir,
                source: manifest.source,
            });
        }
        entries.sort_unstable_by(|a, b| a.name.cmp(&b.name));
        let mut names: std::collections::HashSet<&str> =
            entries.iter().map(|e| e.id().as_str()).collect();
        for entry in &entries {
            if let Some(model) = entry.request_model() {
                if model.as_str() != entry.id().as_str() && !names.insert(model.as_str()) {
                    return Err(Error::Manifest {
                        path: entry.dir.join(MANIFEST),
                        reason: "request model ID already used by another entry",
                    });
                }
            }
        }
        Ok(Self { entries })
    }

    /// Every entry, sorted by ID.
    pub fn entries(&self) -> &[Entry] {
        &self.entries
    }

    /// The entries of one family, sorted by ID.
    pub fn by_family(&self, family: TokenizerFamily) -> impl Iterator<Item = &Entry> {
        self.entries
            .iter()
            .filter(move |entry| entry.family == family)
    }

    /// Looks up an entry by its ID, or by the request model of a single-user-counts entry.
    pub fn get(&self, name: &str) -> Option<&Entry> {
        self.entries
            .binary_search_by(|entry| entry.name.as_str().cmp(name))
            .ok()
            .map(|i| &self.entries[i])
            .or_else(|| {
                self.entries
                    .iter()
                    .find(|e| e.request_model().is_some_and(|id| id.as_str() == name))
            })
    }
}

#[cfg(test)]
mod tests {
    use rstest::{fixture, rstest};

    use super::*;

    #[fixture]
    fn tiktoken_manifest() -> &'static str {
        include_str!("../tokenizers/cl100k_base/tokenizer.toml")
    }

    #[fixture]
    fn hf_manifest() -> &'static str {
        include_str!("../tokenizers/llama3/tokenizer.toml")
    }

    #[fixture]
    fn bundled_registry() -> Registry {
        Registry::read(Registry::bundled_dir()).unwrap()
    }

    #[rstest]
    fn groups_by_algorithm_across_source_formats(
        tiktoken_manifest: &'static str,
        hf_manifest: &'static str,
    ) {
        let dir = tempfile::tempdir().unwrap();
        let write = |id: &str, manifest: &str| {
            fs::create_dir(dir.path().join(id)).unwrap();
            fs::write(dir.path().join(id).join(MANIFEST), manifest).unwrap()
        };
        write("gpt", tiktoken_manifest);
        write("llama", hf_manifest);
        write(
            "bert",
            &hf_manifest.replace("family = \"bpe\"", "family = \"wordpiece\""),
        );
        write(
            "legacy",
            &hf_manifest.replace("family = \"bpe\"", "backend = \"specialized\""),
        );
        let registry = Registry::read(dir.path()).unwrap();
        let names = |family| {
            registry
                .by_family(family)
                .map(|e| e.id().as_str())
                .collect::<Vec<_>>()
        };
        assert_eq!(names(TokenizerFamily::Bpe), ["gpt", "legacy", "llama"]);
        assert_eq!(names(TokenizerFamily::WordPiece), ["bert"]);
        assert!(names(TokenizerFamily::Unigram).is_empty());
    }

    #[rstest]
    fn discovers_untrained_entries_and_paths(tiktoken_manifest: &'static str) {
        let dir = tempfile::tempdir().unwrap();
        for id in ["new.v2", "another"] {
            fs::create_dir(dir.path().join(id)).unwrap();
            fs::write(dir.path().join(id).join(MANIFEST), tiktoken_manifest).unwrap();
        }
        fs::write(dir.path().join("README.md"), "not a tokenizer").unwrap();

        let registry = Registry::read(dir.path()).unwrap();
        let names: Vec<_> = registry.entries().iter().map(|e| e.id().as_str()).collect();
        assert_eq!(names, ["another", "new.v2"]);
        assert!(matches!(&registry.get("new.v2").unwrap().source,
            Source::Tiktoken { encoding, .. } if encoding == "cl100k_base"));
        assert!(registry.get("cl100k_base").is_none());
        let another = registry.get("another").unwrap();
        assert_eq!(
            another.manifest_path(),
            dir.path().join("another/tokenizer.toml")
        );
        assert_eq!(
            another.generated_dir(),
            dir.path().join("another/generated")
        );
        assert_eq!(
            another.model_path(),
            dir.path().join("another/generated/model.toml")
        );
        assert_eq!(
            another.golden_path(),
            dir.path().join("another/generated/golden.toml")
        );
        assert_eq!(
            another.report_path(),
            dir.path().join("another/generated/report.json")
        );
    }

    #[rstest]
    #[case::unknown_family(|m: &str| m.replace("family = \"bpe\"", "family = \"other\""))]
    #[case::missing_family(|m: &str| m.replace("family = \"bpe\"", ""))]
    #[case::legacy_and_family(|m: &str| format!("backend = \"specialized\"\n{m}"))]
    #[case::unknown_source_type(|m: &str| m.replace("type = \"tiktoken\"", "type = \"unknown\""))]
    #[case::empty_encoding(|m: &str| m.replace("encoding = \"cl100k_base\"", "encoding = \"\""))]
    #[case::bad_sha256(|m: &str| m.replace("sha256 = \"", "sha256 = \"Z"))]
    #[case::unexpected_field(|m: &str| format!("{m}\nunexpected = true"))]
    fn rejects_invalid_manifest(
        tiktoken_manifest: &'static str,
        #[case] mutate: fn(&str) -> String,
    ) {
        let dir = tempfile::tempdir().unwrap();
        fs::create_dir(dir.path().join("new.v2")).unwrap();
        fs::write(
            dir.path().join("new.v2").join(MANIFEST),
            mutate(tiktoken_manifest),
        )
        .unwrap();
        let err = Registry::read(dir.path()).err().unwrap();
        assert!(matches!(err, Error::Toml { .. } | Error::Manifest { .. }));
        assert!(err.to_string().contains("new.v2"));
    }

    #[rstest]
    #[case::unchanged("", "", None)]
    #[case::contract("'linear-v1'", "'linear-v2'", Some("contract or training source"))]
    #[case::digest("223921b7", "00000000", Some("contract or training source"))]
    #[case::extra_weight("b = 1.0", "b = 1.0\nc = 1.0", Some("expected 2 weights"))]
    #[case::other_name("b = 1.0", "c = 1.0", Some("missing float weight b"))]
    #[case::infinite("1.0", "inf", Some("finite f32-exact"))]
    #[case::inexact("1.0", "0.1", Some("finite f32-exact"))]
    fn weights_must_fit_the_pin_and_contract(
        tiktoken_manifest: &'static str,
        #[case] from: &str,
        #[case] to: &str,
        #[case] error: Option<&str>,
    ) {
        let registry = Registry::from_manifests(&[("gpt", tiktoken_manifest)]).unwrap();
        let entry = &registry.entries()[0];
        let text = format!(
            "contract = 'linear-v1'\nsource_sha256 = '{}'\n[weights]\na = 0.5\nb = 1.0",
            entry.source.sha256()
        );
        assert!(text.contains(from));
        let parsed = entry.parse_weights(&text.replace(from, to), "linear-v1", &["a", "b"]);
        match error {
            None => assert_eq!(parsed.unwrap(), [0.5, 1.0]),
            Some(error) => assert!(parsed.unwrap_err().contains(error)),
        }
    }

    #[rstest]
    #[case::raw_text("o200k_base", Some("o200k_base"))]
    #[case::muse_glimmer("muse-glimmer", Some("muse-spark"))]
    #[case::solar("solar", Some("mistral-sp-v1"))]
    #[case::nemotron_omni("nemotron-omni", Some("mistral-nemo"))]
    #[case::request_model("claude-4.7-5.x", None)]
    #[case::missing("missing", None)]
    fn estimator_assignment_uses_declared_raw_text_policy(
        #[case] tokenizer: &str,
        #[case] expected: Option<&str>,
    ) {
        use crate::{EstimatorAssignment, EstimatorId, ModelCatalog};
        let catalog = ModelCatalog::read(ModelCatalog::bundled_dir()).unwrap();
        assert_eq!(
            catalog.estimator(TokenizerId::new(tokenizer).unwrap()),
            expected.map(|id| EstimatorId::new(id).unwrap())
        );
    }
}
