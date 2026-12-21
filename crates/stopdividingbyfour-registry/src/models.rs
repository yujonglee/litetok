use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
};

use serde::{Deserialize, Serialize};

use crate::{Error, ModelId, ModelResolver, Result, TokenizerId};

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
}

impl CatalogEntry {
    pub fn id(&self) -> TokenizerId<'_> {
        TokenizerId(&self.name)
    }
}

#[derive(Debug, Default)]
pub struct ModelCatalog {
    entries: BTreeMap<String, CatalogEntry>,
    models: BTreeMap<String, ModelTarget>,
    prefixes: BTreeMap<String, ModelTarget>,
}

#[derive(Debug)]
struct ModelTarget {
    tokenizer: String,
    checkpoint: Option<Box<LabelSource>>,
}

#[derive(Deserialize)]
struct Manifest {
    evidence: String,
    text_counts_sha256: Option<String>,
    label_source: Option<String>,
    #[serde(default)]
    variant: Vec<Variant>,
    #[serde(default)]
    mapping: Vec<Mapping>,
}

#[derive(Deserialize)]
struct Mapping {
    models: Vec<String>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct Variant {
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
        };
        if manifest.variant.is_empty() && manifest.mapping.is_empty() {
            return Err(invalid("expected a variant or model mapping"));
        }
        let add = |index: &mut BTreeMap<String, ModelTarget>,
                   key: String,
                   checkpoint: Option<LabelSource>| {
            if ModelId::new(&key).is_none() {
                return Err(invalid("invalid model ID or prefix"));
            }
            let target = ModelTarget {
                tokenizer: id.as_str().to_owned(),
                checkpoint: checkpoint.map(Box::new),
            };
            if index.insert(key, target).is_some() {
                return Err(invalid("duplicate model ID or prefix"));
            }
            Ok(())
        };
        for mapping in manifest.mapping {
            for model in mapping.models {
                add(&mut self.models, model, None)?;
            }
        }
        for variant in manifest.variant {
            // Reuse the group's download location when it pins identical bytes.
            let checkpoint = |repo: &str| match &entry.label_source {
                Some(LabelSource::HuggingFace { sha256, .. })
                    if variant.sha256.as_ref() == Some(sha256) =>
                {
                    None
                }
                _ => variant.checkpoint(repo),
            };
            for (repo, revision) in &variant.checkpoints {
                if !valid_path(repo) || repo.split('/').count() != 2 || !hex(revision, 40) {
                    return Err(invalid("expected owner/repository and a pinned revision"));
                }
                add(&mut self.models, repo.clone(), checkpoint(repo))?;
            }
            for model in &variant.models {
                let source = variant
                    .checkpoints
                    .keys()
                    .next()
                    .and_then(|repo| checkpoint(repo));
                add(&mut self.models, model.clone(), source)?;
            }
            for prefix in variant.prefixes {
                add(&mut self.prefixes, prefix, None)?;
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

    /// Returns a checkpoint pin only when it differs from the group's label source.
    pub fn checkpoint_override(&self, model: &str) -> Option<&LabelSource> {
        self.models.get(model)?.checkpoint.as_deref()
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

impl ModelResolver for ModelCatalog {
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
            "evidence = 'documented'\n[[mapping]]\nmodels = ['test-v2-special']",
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
        let mapping = "evidence = 'documented'\n[[mapping]]\nmodels = ['org/name']";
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
}
