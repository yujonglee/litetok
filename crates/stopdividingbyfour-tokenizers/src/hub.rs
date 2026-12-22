//! Public Hugging Face Hub adapter. Only metadata and tokenizer data are fetched.
use std::time::Duration;

use serde_json::Value;
use sha2::{Digest, Sha256};
use stopdividingbyfour_registry::{
    sources::{repository, MatchReason},
    LabelSource, ModelCatalog, ModelRegistry, ModelSpec,
};

use crate::{hf, resolver::ResolvedModel, Error};

const METADATA_LIMIT: u64 = 4 << 20;
const TOKENIZER_LIMIT: u64 = 64 << 20;

fn download(url: &str, limit: u64) -> Result<Vec<u8>, Error> {
    let failure = |source| Error::Fetch {
        url: url.into(),
        source,
    };
    ureq::get(url)
        .config()
        .timeout_global(Some(Duration::from_secs(30)))
        .build()
        .call()
        .map_err(failure)?
        .body_mut()
        .with_config()
        .limit(limit)
        .read_to_vec()
        .map_err(failure)
}

pub struct Checkpoint {
    pub revision: String,
    pub bytes: Vec<u8>,
    bases: Vec<String>,
}

impl Checkpoint {
    pub fn fetch(repo: &str) -> Result<Self, Error> {
        if !repository(repo) {
            return Err(Error::InvalidCheckpoint);
        }
        let metadata: Value = serde_json::from_slice(&download(
            &format!("https://huggingface.co/api/models/{repo}"),
            METADATA_LIMIT,
        )?)?;
        let revision = metadata["sha"]
            .as_str()
            .filter(|s| s.len() == 40 && s.bytes().all(|c| c.is_ascii_hexdigit()))
            .ok_or(Error::InvalidCheckpoint)?;
        let bytes = download(
            &format!("https://huggingface.co/{repo}/resolve/{revision}/tokenizer.json"),
            TOKENIZER_LIMIT,
        )?;
        let base = &metadata["cardData"]["base_model"];
        let bases = base
            .as_array()
            .map(Vec::as_slice)
            .unwrap_or(std::slice::from_ref(base))
            .iter()
            .filter_map(Value::as_str)
            .map(str::to_owned)
            .collect();
        Ok(Self {
            revision: revision.into(),
            bytes,
            bases,
        })
    }
}

pub struct HuggingFace<'a>(pub &'a ModelCatalog);

impl ModelRegistry<ResolvedModel, Error> for HuggingFace<'_> {
    fn lookup(&self, repo: &str) -> Result<Option<ResolvedModel>, Error> {
        if !repository(repo) {
            return Ok(None);
        }
        let checkpoint = match Checkpoint::fetch(repo) {
            // Anonymous Hub requests also return 401 for nonexistent or private IDs.
            Err(Error::Fetch {
                source: ureq::Error::StatusCode(401 | 404),
                ..
            }) => return Ok(None),
            result => result?,
        };
        self.resolve(repo, checkpoint, |revision| {
            let url = format!("https://huggingface.co/{repo}/resolve/{revision}/config.json");
            parse_config(download(&url, METADATA_LIMIT))
        })
        .map(Some)
    }
}

type Config = Option<(String, usize)>;

fn parse_config(response: Result<Vec<u8>, Error>) -> Result<Config, Error> {
    let bytes = match response {
        Err(Error::Fetch {
            source: ureq::Error::StatusCode(404),
            ..
        }) => return Ok(None),
        result => result?,
    };
    let config: Value = serde_json::from_slice(&bytes)?;
    let text = config.get("text_config").unwrap_or(&config);
    let object = text.as_object().ok_or(Error::InvalidCheckpoint)?;
    match (object.get("model_type"), object.get("vocab_size")) {
        (Some(kind), Some(size)) => Ok(Some((
            kind.as_str()
                .filter(|s| !s.is_empty())
                .ok_or(Error::InvalidCheckpoint)?
                .into(),
            size.as_u64()
                .and_then(|v| usize::try_from(v).ok())
                .filter(|n| *n > 0)
                .ok_or(Error::InvalidCheckpoint)?,
        ))),
        _ => Ok(None),
    }
}

impl HuggingFace<'_> {
    fn resolve(
        &self,
        repo: &str,
        checkpoint: Checkpoint,
        config: impl FnOnce(&str) -> Result<Config, Error>,
    ) -> Result<ResolvedModel, Error> {
        let Checkpoint {
            bytes,
            bases,
            revision,
        } = checkpoint;
        let tokenizer = hf::from_bytes(&bytes)?;
        let family = hf::family(&tokenizer);
        let hash = format!("{:x}", Sha256::digest(&bytes));
        let mut verification_pending = false;
        let matched = if let Some(entry) = self.0.by_fingerprint(&hash) {
            Some((entry, MatchReason::Fingerprint))
        } else {
            let config = config(&revision);
            verification_pending = config.is_err();
            let counts = self
                .0
                .probe_texts()
                .iter()
                .map(|text| hf::count_raw(&tokenizer, text))
                .collect::<hf::Result<Vec<_>>>();
            // A tokenizer can reject individual probes and still encode the requested input.
            counts.ok().and_then(|counts| {
                let config = config.ok()?;
                self.0.match_checkpoint(
                    &bases,
                    config.as_ref().map(|(kind, size)| (kind.as_str(), *size)),
                    family,
                    &counts,
                )
            })
        };
        let (id, estimator, reason) = match matched {
            Some((entry, reason)) => (entry.id().to_string(), entry.estimator.clone(), reason),
            None => (format!("hf-{hash}"), None, MatchReason::ExactOnly),
        };
        Ok(ResolvedModel {
            spec: ModelSpec::text(&id)
                .ok_or(Error::InvalidCheckpoint)?
                .with_assignment(
                    estimator
                        .as_ref()
                        .and_then(|p| stopdividingbyfour_registry::EstimatorId::new(&p.id)),
                )
                .checkpoint(),
            verification_pending,
            tokenizer: id,
            family,
            estimator,
            reason,
            sources: vec![LabelSource::HuggingFace {
                repo: repo.into(),
                revision,
                file: "tokenizer.json".into(),
                sha256: hash,
            }],
            framing: None,
            api: None,
            loaded: Some(tokenizer),
            file_bytes: bytes.len() as u32,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use stopdividingbyfour_registry::{
        sources::{Artifact, SourceLock},
        TokenizerFamily,
    };

    #[test]
    fn discovery_keeps_the_requested_file_and_skips_config_for_known_bytes() {
        let bytes = br#"{"version":"1.0","pre_tokenizer":{"type":"WhitespaceSplit"},"model":{"type":"WordLevel","vocab":{"[UNK]":0,"hello":1},"unk_token":"[UNK]"}}"#;
        let hash = format!("{:x}", Sha256::digest(bytes));
        let tokenizer = format!("hf-{hash}");
        let mut lock = SourceLock::default();
        lock.artifact.push(Artifact {
            tokenizer: tokenizer.clone(),
            family: TokenizerFamily::WordLevel,
            sha256: hash,
            reason: MatchReason::ExactOnly,
            controls_sha256: None,
            checkpoints: [("org/original".into(), "a".repeat(40))].into(),
        });
        let dir = tempfile::tempdir().unwrap();
        let catalog = ModelCatalog::from_lock(dir.path(), lock).unwrap();
        let hub = HuggingFace(&catalog);
        assert!(hub.lookup("not/a/repo").unwrap().is_none());
        let checkpoint = |bytes| Checkpoint {
            bytes,
            revision: "b".repeat(40),
            bases: vec![],
        };
        let matched = hub
            .resolve("org/fork", checkpoint(bytes.to_vec()), |_| {
                panic!("unexpected config load")
            })
            .unwrap();
        assert_eq!(matched.reason, MatchReason::Fingerprint);
        assert_eq!(matched.tokenizer, tokenizer);
        assert!(
            matches!(&matched.sources[..], [LabelSource::HuggingFace { repo, revision, .. }] if repo == "org/fork" && *revision == "b".repeat(40))
        );
        let changed = hub
            .resolve(
                "org/new",
                checkpoint([bytes.as_slice(), b" "].concat()),
                |_| Ok(None),
            )
            .unwrap();
        assert!(!changed.verification_pending);
        let transient = hub
            .resolve(
                "org/new",
                checkpoint([bytes.as_slice(), b" "].concat()),
                |_| {
                    parse_config(Err(Error::Fetch {
                        url: "config.json".into(),
                        source: ureq::Error::StatusCode(503),
                    }))
                },
            )
            .unwrap();
        assert!(transient.verification_pending);
        assert!(transient.estimator.is_none());
        assert_eq!(
            hf::count_raw(transient.loaded.as_ref().unwrap(), "hello").unwrap(),
            1
        );
        assert!(parse_config(Ok(b"broken".to_vec())).is_err());
        assert_eq!(
            parse_config(Err(Error::Fetch {
                url: "config.json".into(),
                source: ureq::Error::StatusCode(404)
            }))
            .unwrap(),
            None
        );
        assert_eq!(changed.reason, MatchReason::ExactOnly);
        assert_ne!(changed.tokenizer, tokenizer);
        assert!(changed.estimator.is_none());
        assert_eq!(
            hf::count_raw(changed.loaded.as_ref().unwrap(), "hello hello").unwrap(),
            2
        );
    }
}
