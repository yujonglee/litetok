//! Source adapters and the offline snapshot. Discovery does not require a pin.
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::{Path, PathBuf},
};

use serde::{de::DeserializeOwned, Deserialize, Serialize};

use crate::{snapshot::hex, Error, Result, TokenizerFamily, TokenizerId};

pub const LOCK: &str = "sources.lock.toml";
/// Rules for checkpoints and aliases, next to the family directories.
pub const RULES: &str = "sources.toml";
const TOKENIZER_JSON: &str = "tokenizer.json";

/// Parser and digest for a pinned tokenizer. Hub JSON errors identify the repository.
#[derive(Debug, PartialEq, Eq)]
pub enum TokenizerFile<'a> {
    HuggingFace { repo: &'a str, sha256: &'a str },
    Tekken { sha256: &'a str },
    SentencePiece { sha256: &'a str },
}

impl crate::LabelSource {
    /// Formats the server accepts from a complete family's checkpoint list.
    /// Direct SentencePiece URLs only enter that list with `serve = true`.
    pub fn served_file(&self) -> Option<TokenizerFile<'_>> {
        self.classify(false)
    }

    fn classify(&self, allow_hub_sentencepiece: bool) -> Option<TokenizerFile<'_>> {
        match self {
            Self::HuggingFace {
                file, repo, sha256, ..
            } if tokenizer_json(file) => Some(TokenizerFile::HuggingFace { repo, sha256 }),
            Self::HuggingFace { file, sha256, .. } if tekken_json(file) => {
                Some(TokenizerFile::Tekken { sha256 })
            }
            Self::HuggingFace { file, sha256, .. }
                if allow_hub_sentencepiece && file.ends_with(".model") =>
            {
                Some(TokenizerFile::SentencePiece { sha256 })
            }
            Self::TokenizerJson { url, sha256 } => {
                Some(TokenizerFile::HuggingFace { repo: url, sha256 })
            }
            Self::Tekken { sha256, .. } => Some(TokenizerFile::Tekken { sha256 }),
            Self::SentencePiece { sha256, .. } => Some(TokenizerFile::SentencePiece { sha256 }),
            _ => None,
        }
    }
}

impl crate::CatalogEntry {
    /// A Hub `.model` can contain just ranks. Only complete families can use it for labels.
    pub fn tokenizer_file<'a>(&self, pin: &'a crate::LabelSource) -> Option<TokenizerFile<'a>> {
        if !self.complete {
            return None;
        }
        pin.classify(true)
    }
}

/// Files eligible for the Hub JSON tokenizer parser, including renamed files.
/// Mistral's tekken.json uses a different format.
fn tokenizer_json(file: &str) -> bool {
    file.ends_with(".json") && !tekken_json(file)
}

pub fn tekken_json(file: &str) -> bool {
    file.rsplit('/').next() == Some("tekken.json")
}

pub(crate) fn valid_path(value: &str) -> bool {
    value.split('/').all(|s| {
        !matches!(s, "" | "." | "..")
            && s.bytes()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'.' | b'_' | b'-'))
    })
}

pub fn repository(id: &str) -> bool {
    id.len() <= 193
        && id.split('/').count() == 2
        && valid_path(id)
        && id.split('/').all(|part| {
            part.len() <= 96
                && !part.starts_with(['.', '-'])
                && !part.ends_with(['.', '-'])
                && !part.contains("..")
                && !part.contains("--")
        })
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Declarations {
    pub source: Vec<Rule>,
}

#[derive(Debug, Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase", deny_unknown_fields)]
pub(crate) enum Rule {
    HuggingFace {
        model_type: String,
        vocab_size: usize,
        tokenizer: String,
    },
    Alias {
        models: Vec<String>,
        tokenizer: String,
    },
}

#[derive(Debug, Clone, Default, Deserialize, Serialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Probes {
    pub texts: Vec<String>,
    pub counts: BTreeMap<String, Vec<usize>>,
}

pub(crate) fn read(path: &Path) -> Result<String> {
    fs::read_to_string(path).map_err(|source| Error::Io {
        path: path.into(),
        source,
    })
}

/// `path` names the file in errors.
pub(crate) fn parse_toml<T: DeserializeOwned>(path: &Path, text: &str) -> Result<T> {
    toml::from_str(text).map_err(|source| Error::Toml {
        path: path.into(),
        source,
    })
}

pub(crate) fn read_toml<T: DeserializeOwned>(path: &Path) -> Result<T> {
    parse_toml(path, &read(path)?)
}

fn exists(path: &Path) -> Result<bool> {
    path.try_exists().map_err(|source| Error::Io {
        path: path.into(),
        source,
    })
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

/// The text of every family file and of [`RULES`], by path relative to `root`.
pub fn declarations(root: &Path) -> Result<BTreeMap<PathBuf, String>> {
    let mut files = BTreeMap::new();
    let mut add = |path: &Path| {
        let name = path.strip_prefix(root).expect("a path under the root");
        files.insert(name.to_owned(), read(path)?);
        Ok(())
    };
    for kind in paths(root)?.into_iter().filter(|p| p.is_dir()) {
        for path in paths(&kind)? {
            if path.extension().is_some_and(|ext| ext == "toml") {
                add(&path)?;
            }
        }
    }
    let rules = root.join(RULES);
    if exists(&rules)? {
        add(&rules)?;
    }
    Ok(files)
}

pub use crate::snapshot::MatchReason;

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Artifact {
    pub tokenizer: String,
    pub family: TokenizerFamily,
    /// The file's path in each checkpoint's repository.
    #[serde(default = "default_file", skip_serializing_if = "is_default_file")]
    pub file: String,
    pub sha256: String,
    pub reason: MatchReason,
    pub controls_sha256: Option<String>,
    pub checkpoints: BTreeMap<String, String>,
}

fn default_file() -> String {
    TOKENIZER_JSON.into()
}

fn is_default_file(file: &str) -> bool {
    file == TOKENIZER_JSON
}

#[derive(Clone, Default, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct SourceLock {
    pub artifact: Vec<Artifact>,
    #[serde(default)]
    pub probes: Probes,
    /// The tokenizer whose labels trained each tokenizer's raw-text weights. A tokenizer with a
    /// fit of its own maps to itself.
    #[serde(default)]
    pub fits: BTreeMap<String, String>,
    /// Full-corpus count digests by tokenizer file SHA-256 or tiktoken encoding. Equal digests
    /// mean equal counts.
    #[serde(default)]
    pub raw_counts: BTreeMap<String, String>,
}

impl SourceLock {
    pub fn read(root: &Path) -> Result<Self> {
        let path = root.join(LOCK);
        if !exists(&path)? {
            return Ok(Self::default());
        }
        read_toml(&path)
    }

    pub fn validate(&self, root: &Path) -> Result<()> {
        let mut seen = BTreeSet::new();
        let mut hashes = BTreeSet::new();
        let invalid = |reason| Error::Manifest {
            path: root.join(LOCK),
            reason,
        };
        for artifact in &self.artifact {
            if !hex(&artifact.sha256, 64)
                || !hashes.insert(&artifact.sha256)
                || !valid_path(&artifact.file)
                || artifact.checkpoints.is_empty()
                || TokenizerId::new(&artifact.tokenizer).is_none()
                || artifact
                    .controls_sha256
                    .as_ref()
                    .is_some_and(|digest| !hex(digest, 64))
            {
                return Err(invalid("invalid or duplicate tokenizer artifact"));
            }
            for (repo, revision) in &artifact.checkpoints {
                if !repository(repo) || !seen.insert(repo) || !hex(revision, 40) {
                    return Err(invalid("invalid or duplicate checkpoint in lock"));
                }
            }
        }
        if self
            .raw_counts
            .iter()
            .any(|(id, value)| TokenizerId::new(id).is_none() || !hex(value, 64))
        {
            return Err(invalid("invalid raw count evidence"));
        }
        if self.probes.counts.iter().any(|(id, counts)| {
            TokenizerId::new(id).is_none()
                || counts.is_empty()
                || counts.len() != self.probes.texts.len()
        }) {
            return Err(invalid("invalid tokenizer probe counts"));
        }
        Ok(())
    }
}
