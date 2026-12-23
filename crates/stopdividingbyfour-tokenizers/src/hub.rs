//! Public Hugging Face Hub adapter. Only metadata and tokenizer data are fetched.
use std::{sync::LazyLock, time::Duration};

use serde_json::Value;
use sha2::{Digest, Sha256};
use stopdividingbyfour_registry::{
    sources::{repository, MatchReason},
    LabelSource, ModelCatalog, ModelRegistry, ModelSpec,
};
use ureq::{http::HeaderValue, typestate::WithoutBody, RequestBuilder};

use crate::{hf, resolver::ResolvedModel, Error};

const METADATA_LIMIT: u64 = 4 << 20;
const TOKENIZER_LIMIT: u64 = 64 << 20;

static AGENT: LazyLock<ureq::Agent> = LazyLock::new(ureq::Agent::new_with_defaults);

pub(crate) fn get(url: &str) -> Result<RequestBuilder<WithoutBody>, Error> {
    request(url, std::env::var("HF_TOKEN").ok().as_deref())
}

// Pinned sources can also be direct URLs outside the Hub. Keep ureq's default
// policy of stripping Authorization on redirects, including CDN downloads.
fn request(url: &str, token: Option<&str>) -> Result<RequestBuilder<WithoutBody>, Error> {
    let request = AGENT.get(url);
    let hub = request.uri_ref().is_some_and(|uri| {
        uri.scheme_str() == Some("https")
            && uri
                .authority()
                .is_some_and(|a| a.as_str() == "huggingface.co")
    });
    let request = request.header("User-Agent", "stopdividingbyfour");
    let Some(token) = token.map(str::trim).filter(|t| hub && !t.is_empty()) else {
        return Ok(request);
    };
    let mut header =
        HeaderValue::from_str(&format!("Bearer {token}")).map_err(|_| Error::InvalidHubToken)?;
    header.set_sensitive(true);
    Ok(request.header("Authorization", header))
}

type Timeouts = fn(RequestBuilder<WithoutBody>) -> RequestBuilder<WithoutBody>;

fn discovery_timeout(request: RequestBuilder<WithoutBody>) -> RequestBuilder<WithoutBody> {
    request
        .config()
        .timeout_global(Some(Duration::from_secs(30)))
        .build()
}

pub(crate) fn download(url: &str, limit: u64, timeouts: Timeouts) -> Result<Vec<u8>, Error> {
    let failure = |source| Error::Fetch {
        url: url.into(),
        source,
    };
    timeouts(get(url)?)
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
    /// The path of the fetched file in the repository.
    pub file: &'static str,
    pub bytes: Vec<u8>,
    bases: Vec<String>,
}

// A server credential must not expand which repositories callers can discover.
fn public_revision(metadata: &Value) -> Result<&str, Error> {
    if metadata["private"] == true || metadata["gated"].is_string() || metadata["gated"] == true {
        return Err(Error::RestrictedCheckpoint);
    }
    if metadata["private"] != false || metadata["gated"] != false {
        return Err(Error::InvalidCheckpoint);
    }
    metadata["sha"]
        .as_str()
        .filter(|s| s.len() == 40 && s.bytes().all(|c| c.is_ascii_hexdigit()))
        .ok_or(Error::InvalidCheckpoint)
}

/// The first of `files` that the repository has.
fn first_file(
    files: &[&'static str],
    mut fetch: impl FnMut(&str) -> Result<Vec<u8>, Error>,
) -> Result<(&'static str, Vec<u8>), Error> {
    let (last, others) = files.split_last().ok_or(Error::InvalidCheckpoint)?;
    for file in others {
        match fetch(file) {
            Err(Error::Fetch {
                source: ureq::Error::StatusCode(404),
                ..
            }) => continue,
            result => return Ok((file, result?)),
        }
    }
    Ok((last, fetch(last)?))
}

impl Checkpoint {
    /// Fetches the first of `files` that the repository has at its current revision. `timeouts`
    /// apply to the file only.
    pub fn fetch(repo: &str, files: &[&'static str], timeouts: Timeouts) -> Result<Self, Error> {
        if !repository(repo) {
            return Err(Error::InvalidCheckpoint);
        }
        let metadata: Value = serde_json::from_slice(&download(
            &format!("https://huggingface.co/api/models/{repo}"),
            METADATA_LIMIT,
            discovery_timeout,
        )?)?;
        let revision = public_revision(&metadata)?;
        let (file, bytes) = first_file(files, |file| {
            let url = format!("https://huggingface.co/{repo}/resolve/{revision}/{file}");
            download(&url, TOKENIZER_LIMIT, timeouts)
        })?;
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
            file,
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
        let checkpoint = match Checkpoint::fetch(repo, &["tokenizer.json"], discovery_timeout) {
            Err(Error::RestrictedCheckpoint) => return Ok(None),
            // Anonymous Hub requests also return 401 for nonexistent or private IDs.
            Err(Error::Fetch {
                source: ureq::Error::StatusCode(401 | 404),
                ..
            }) => return Ok(None),
            result => result?,
        };
        self.resolve(repo, checkpoint, |revision| fetch_config(repo, revision))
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
    let kind = object
        .get("model_type")
        .map(|v| {
            v.as_str()
                .filter(|s| !s.is_empty())
                .ok_or(Error::InvalidCheckpoint)
        })
        .transpose()?;
    let size = object
        .get("vocab_size")
        .map(|v| {
            v.as_u64()
                .and_then(|v| usize::try_from(v).ok())
                .filter(|n| *n > 0)
                .ok_or(Error::InvalidCheckpoint)
        })
        .transpose()?;
    Ok(kind.zip(size).map(|(name, size)| (name.to_owned(), size)))
}

fn fetch_config(repo: &str, revision: &str) -> Result<Config, Error> {
    let url = format!("https://huggingface.co/{repo}/resolve/{revision}/config.json");
    parse_config(download(&url, METADATA_LIMIT, discovery_timeout))
}

/// Retain the verified revision and probe results while config is unavailable.
#[derive(Clone)]
pub(crate) struct Pending {
    bases: Vec<String>,
    counts: Vec<usize>,
}

impl HuggingFace<'_> {
    /// Retry only the optional config for the same parsed checkpoint.
    pub fn retry_verification(&self, model: &mut ResolvedModel) -> Result<(), Error> {
        let Some(LabelSource::HuggingFace { repo, revision, .. }) = model.sources.first() else {
            return Err(Error::InvalidCheckpoint);
        };
        if model.verification_pending() {
            let config = fetch_config(repo, revision)?;
            self.verify(model, config);
        }
        Ok(())
    }

    fn verify(&self, model: &mut ResolvedModel, config: Config) {
        let Some(pending) = model.pending.take() else {
            return;
        };
        if let Some((entry, reason)) = self.0.match_checkpoint(
            &pending.bases,
            config.as_ref().map(|(kind, size)| (kind.as_str(), *size)),
            model.family,
            &pending.counts,
        ) {
            model.tokenizer = entry.id().to_string();
            model.estimator = entry.estimator.clone();
            model.reason = reason;
            model.spec = ModelSpec::text(&model.tokenizer)
                .expect("validated tokenizer")
                .with_assignment(entry.estimator_id())
                .checkpoint();
        }
    }

    fn resolve(
        &self,
        repo: &str,
        checkpoint: Checkpoint,
        config: impl FnOnce(&str) -> Result<Config, Error>,
    ) -> Result<ResolvedModel, Error> {
        let Checkpoint {
            file,
            bytes,
            bases,
            revision,
        } = checkpoint;
        let tokenizer = hf::from_bytes(&bytes)?;
        let family = hf::family(&tokenizer);
        let hash = format!("{:x}", Sha256::digest(&bytes));
        let known = self.0.by_fingerprint(&hash);
        let (id, estimator, reason) = match known {
            Some(entry) => (
                entry.id().to_string(),
                entry.estimator.clone(),
                MatchReason::Fingerprint,
            ),
            None => (format!("hf-{hash}"), None, MatchReason::ExactOnly),
        };
        let mut model = ResolvedModel {
            spec: ModelSpec::text(&id)
                .ok_or(Error::InvalidCheckpoint)?
                .with_assignment(known.and_then(|entry| entry.estimator_id()))
                .checkpoint(),
            pending: None,
            tokenizer: id,
            family,
            estimator,
            reason,
            complete: true,
            sources: vec![LabelSource::HuggingFace {
                repo: repo.into(),
                revision: revision.clone(),
                file: file.into(),
                sha256: hash,
            }],
            api: None,
            loaded: None,
            file_bytes: bytes.len() as u32,
        };
        if known.is_none() {
            // A tokenizer may reject a probe and still encode the requested input.
            let counts = self
                .0
                .probe_texts()
                .iter()
                .map(|text| hf::count_raw(&tokenizer, text))
                .collect::<hf::Result<Vec<_>>>();
            if let Ok(counts) = counts {
                model.pending = Some(Pending { bases, counts });
                if let Ok(config) = config(&revision) {
                    self.verify(&mut model, config);
                }
            }
        }
        model.loaded = Some(tokenizer);
        Ok(model)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hub_token_is_optional_sensitive_and_scoped_to_the_hub() {
        let hub = "https://huggingface.co/api/models/org/model";
        for url in [
            hub,
            "https://huggingface.co/org/model/resolve/main/tokenizer.json",
        ] {
            let req = request(url, Some(" example ")).unwrap();
            assert_eq!(
                req.headers_ref().unwrap()["user-agent"],
                "stopdividingbyfour"
            );
            let auth = &req.headers_ref().unwrap()["authorization"];
            assert_eq!(auth, "Bearer example");
            assert!(auth.is_sensitive());
        }
        for (url, token) in [
            (hub, None),
            (hub, Some("  ")),
            ("http://huggingface.co/file", Some("example")),
            ("https://huggingface.co.example.org/file", Some("example")),
            ("https://huggingface.co@example.org/file", Some("example")),
            ("https://huggingface.co:8443/file", Some("example")),
        ] {
            let req = request(url, token).unwrap();
            assert!(!req.headers_ref().unwrap().contains_key("authorization"));
        }
        assert!(matches!(
            request(hub, Some("a\nb")),
            Err(Error::InvalidHubToken)
        ));
    }

    #[test]
    fn discovery_rejects_restricted_repositories_before_downloading_files() {
        assert!(matches!(
            public_revision(&serde_json::json!({})),
            Err(Error::InvalidCheckpoint)
        ));
        let mut metadata =
            serde_json::json!({"private": false, "gated": false, "sha": "a".repeat(40)});
        assert!(public_revision(&metadata).is_ok());
        metadata["private"] = true.into();
        assert!(matches!(
            public_revision(&metadata),
            Err(Error::RestrictedCheckpoint)
        ));
        metadata["private"] = false.into();
        metadata["gated"] = "manual".into();
        assert!(matches!(
            public_revision(&metadata),
            Err(Error::RestrictedCheckpoint)
        ));
    }

    #[test]
    fn only_a_missing_file_falls_back_to_the_next() {
        let failure = |status| Error::Fetch {
            url: "file".into(),
            source: ureq::Error::StatusCode(status),
        };
        let fetch = |status| {
            first_file(&["tokenizer.json", "tekken.json"], |file| match file {
                "tekken.json" => Ok(b"tekken".to_vec()),
                _ if status == 200 => Ok(b"json".to_vec()),
                _ => Err(failure(status)),
            })
        };
        assert_eq!(fetch(200).unwrap(), ("tokenizer.json", b"json".to_vec()));
        assert_eq!(fetch(404).unwrap(), ("tekken.json", b"tekken".to_vec()));
        assert!(fetch(503).is_err());
        assert!(first_file(&["tokenizer.json"], |_| Err(failure(404))).is_err());
    }

    #[test]
    fn discovery_keeps_the_requested_file_and_skips_config_for_known_bytes() {
        let bytes = br#"{"version":"1.0","pre_tokenizer":{"type":"WhitespaceSplit"},"model":{"type":"WordLevel","vocab":{"[UNK]":0,"hello":1},"unk_token":"[UNK]"}}"#;
        let hash = format!("{:x}", Sha256::digest(bytes));
        let tokenizer = "example";
        let family = format!(
            r#"evidence = "file"
[[source]]
kind = "huggingface"
file = "tokenizer.json"
sha256 = "{hash}"
[source.checkpoints]
"org/original" = "{}"
"#,
            "a".repeat(40)
        );
        let families = [("wordlevel/example.toml".into(), family)].into();
        let catalog = ModelCatalog::parse("".as_ref(), &families, Default::default()).unwrap();
        let hub = HuggingFace(&catalog);
        assert!(hub.lookup("not/a/repo").unwrap().is_none());
        let checkpoint = |bytes| Checkpoint {
            file: "tokenizer.json",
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
        assert!(!changed.verification_pending());
        let mut transient = hub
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
        assert!(transient.verification_pending());
        assert!(transient.estimator.is_none());
        assert_eq!(
            hf::count_raw(transient.loaded.as_ref().unwrap(), "hello").unwrap(),
            1
        );
        hub.verify(&mut transient, Some(("unrecognized".into(), 123)));
        assert!(!transient.verification_pending());
        assert!(transient.estimator.is_none());
        assert_eq!(
            hf::count_raw(transient.loaded.as_ref().unwrap(), "hello").unwrap(),
            1
        );
        assert!(parse_config(Ok(b"broken".to_vec())).is_err());
        assert!(parse_config(Ok(br#"{"vocab_size":"invalid"}"#.to_vec())).is_err());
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
