use std::{
    path::PathBuf,
    sync::{Arc, OnceLock},
    time::{Duration, Instant},
};

use crate::error::ApiError;
use backon::{BackoffBuilder, ExponentialBackoff, ExponentialBuilder};
use moka::future::Cache;
use sentencepiece::SentencePieceProcessor;
use stopdividingbyfour::Countable;
use stopdividingbyfour_registry::{
    sources::{repository, tekken_json, tokenizer_json},
    LabelSource, ModelCatalog, ModelRegistry,
};
use stopdividingbyfour_tokenizers::{
    fetch_from_mirrors,
    hf::{self, Error, Tokenizer},
    hub::HuggingFace,
    resolver::ResolvedModel,
    tekken, Error as HubError, Tekken,
};
use tokio::{sync::Semaphore, task::spawn_blocking};

#[derive(Clone)]
pub enum FileCounter {
    HuggingFace(Tokenizer),
    Tekken(Arc<Tekken>),
    SentencePiece(Arc<SentencePieceProcessor>),
}

impl FileCounter {
    pub const fn engine(&self) -> super::EngineKind {
        match self {
            Self::HuggingFace(_) => super::EngineKind::HuggingFace,
            Self::Tekken(_) => super::EngineKind::Tekken,
            Self::SentencePiece(_) => super::EngineKind::SentencePiece,
        }
    }

    pub fn count(&self, input: &(impl Countable + ?Sized)) -> Result<usize, Error> {
        let options = hf::raw_options();
        let mut tokens = Vec::new();
        let mut total = input.overhead();
        let mut error = None;
        input.texts(&mut |text| {
            if error.is_some() {
                return;
            }
            tokens.clear();
            let count = match self {
                Self::HuggingFace(tokenizer) => tokenizer
                    .encode_into(text, &options, &mut tokens)
                    .map(|()| tokens.len()),
                Self::Tekken(bpe) => Ok(bpe.count_ordinary(text)),
                Self::SentencePiece(processor) => processor
                    .encode(text)
                    .map(|pieces| pieces.len())
                    .map_err(Error::from),
            };
            match count {
                Ok(n) => total += n,
                Err(err) => error = Some(err),
            }
        });
        if let Some(err) = error {
            return Err(err);
        }
        Ok(total)
    }
}

enum Format {
    HuggingFace,
    Tekken,
    SentencePiece,
}

pub struct FilePin<'a> {
    format: Format,
    pub sha256: &'a str,
    pub urls: Vec<String>,
}

impl<'a> FilePin<'a> {
    pub fn from_sources(sources: &'a [LabelSource]) -> Option<Self> {
        let (format, sha256) = match sources.first()? {
            LabelSource::HuggingFace { file, sha256, .. } if tokenizer_json(file) => {
                (Format::HuggingFace, sha256)
            }
            LabelSource::HuggingFace { file, sha256, .. } if tekken_json(file) => {
                (Format::Tekken, sha256)
            }
            LabelSource::Tekken { sha256, .. } => (Format::Tekken, sha256),
            LabelSource::SentencePiece { sha256, .. } => (Format::SentencePiece, sha256),
            _ => return None,
        };
        let urls = sources.iter().filter_map(LabelSource::url).collect();
        Some(Self {
            format,
            sha256,
            urls,
        })
    }
}

#[derive(Clone)]
enum Loaded {
    Pinned {
        tokenizer: FileCounter,
        file_bytes: u32,
    },
    Discovered(Arc<Discovery>),
    Missing,
}

impl Loaded {
    fn weight(&self) -> u32 {
        match self {
            Self::Pinned { file_bytes, .. } => *file_bytes,
            Self::Discovered(discovery) => discovery.initial.file_bytes,
            // Charge for the repository key and cache entry even without a file.
            Self::Missing => 512,
        }
    }
}

/// Exact counts can continue using the checkpoint during a metadata retry.
struct Discovery {
    initial: Arc<ResolvedModel>,
    verified: OnceLock<Arc<ResolvedModel>>,
    retry: Option<Arc<tokio::sync::Mutex<VerificationRetry>>>,
}

/// Schedule retries across estimate requests without sleeping in the request path.
struct VerificationRetry {
    next: Instant,
    delays: ExponentialBackoff,
}

impl VerificationRetry {
    fn new(now: Instant) -> Self {
        let mut delays = ExponentialBuilder::default()
            .with_min_delay(Duration::from_secs(5))
            // Backon adds up to one base delay of jitter after applying the cap.
            .with_max_delay(Duration::from_secs(30))
            .with_jitter()
            .without_max_times()
            .build();
        let next = now + delays.next().expect("unbounded backoff");
        Self { next, delays }
    }

    fn failed(&mut self, now: Instant) {
        self.next = now + self.delays.next().expect("unbounded backoff");
    }
}

impl Discovery {
    async fn resolve(
        self: &Arc<Self>,
        catalog: &Arc<ModelCatalog>,
        loads: &Arc<Semaphore>,
        mode: super::Mode,
    ) -> Result<Arc<ResolvedModel>, ApiError> {
        if let Some(model) = self.verified.get() {
            return Ok(model.clone());
        }
        let (super::Mode::Estimate, Some(retry)) = (mode, &self.retry) else {
            return Ok(self.initial.clone());
        };
        // Coalesce retries for the same revision without blocking other repositories.
        let mut retry = retry.clone().lock_owned().await;
        if let Some(model) = self.verified.get() {
            return Ok(model.clone());
        }
        if Instant::now() < retry.next {
            return Err(ApiError::Unavailable);
        }
        let permit = loads
            .clone()
            .acquire_owned()
            .await
            .map_err(|_| ApiError::Internal)?;
        let catalog = catalog.clone();
        let discovery = self.clone();
        // Finish updating the shared state even if the requesting client disconnects.
        spawn_blocking(move || {
            let _permit = permit;
            let mut model = (*discovery.initial).clone();
            if HuggingFace(&catalog)
                .retry_verification(&mut model)
                .is_err()
            {
                retry.failed(Instant::now());
                return Err(ApiError::Unavailable);
            }
            Ok(discovery.verified.get_or_init(|| Arc::new(model)).clone())
        })
        .await
        .map_err(|_| ApiError::Unavailable)?
    }
}

struct DiscoveryExpiry;

impl moka::Expiry<String, Loaded> for DiscoveryExpiry {
    fn expire_after_create(
        &self,
        _: &String,
        value: &Loaded,
        _: std::time::Instant,
    ) -> Option<Duration> {
        match value {
            Loaded::Pinned { .. } => None,
            Loaded::Discovered(_) => Some(Duration::from_secs(3600)),
            Loaded::Missing => Some(Duration::from_secs(60)),
        }
    }
}

/// Pinned digests and discovered repositories share the same capacity and load limit.
pub struct HfCache {
    directory: PathBuf,
    entries: Cache<String, Loaded>,
    loads: Arc<Semaphore>,
}

impl HfCache {
    pub fn new(directory: PathBuf, capacity: u64, idle: Duration, max_loads: usize) -> Self {
        // Serialized size is a stable proxy for the relative cost of different vocabularies.
        let entries = Cache::builder()
            .max_capacity(capacity)
            .weigher(|_: &String, value: &Loaded| value.weight())
            .time_to_idle(idle)
            .expire_after(DiscoveryExpiry)
            .build();
        Self {
            directory,
            entries,
            loads: Arc::new(Semaphore::new(max_loads.max(1))),
        }
    }

    pub async fn get(
        &self,
        digest: &str,
        urls: impl IntoIterator<Item = String>,
    ) -> Result<Tokenizer, Arc<Error>> {
        let pin = FilePin {
            format: Format::HuggingFace,
            sha256: digest,
            urls: urls.into_iter().collect(),
        };
        match self.load(pin).await? {
            FileCounter::HuggingFace(tokenizer) => Ok(tokenizer),
            _ => Err(Arc::new("expected Hugging Face tokenizer".into())),
        }
    }

    pub(super) async fn load(&self, pin: FilePin<'_>) -> Result<FileCounter, Arc<Error>> {
        let FilePin {
            format,
            sha256: digest,
            urls,
        } = pin;
        if digest.len() != 64 || !digest.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err(Arc::new("invalid tokenizer digest".into()));
        }
        // Aliases and concurrent requests share one initialization. Failed loads can retry.
        self.entries
            .try_get_with_by_ref(digest, async {
                let permit = self.loads.clone().acquire_owned().await?;
                let directory = self.directory.clone();
                let digest = digest.to_owned();
                spawn_blocking(move || {
                    // Keep the permit until parsing finishes even if the client disconnects.
                    let _permit = permit;
                    let data = fetch_from_mirrors(&directory, &urls, &digest)?;
                    Ok(Loaded::Pinned {
                        tokenizer: match format {
                            Format::HuggingFace => FileCounter::HuggingFace(hf::from_bytes(&data)?),
                            Format::Tekken => FileCounter::Tekken(Arc::new(tekken(&data)?)),
                            Format::SentencePiece => FileCounter::SentencePiece(Arc::new(
                                SentencePieceProcessor::from_serialized_proto(&data)?,
                            )),
                        },
                        file_bytes: data.len().try_into()?,
                    })
                })
                .await?
            })
            .await
            .map(|loaded| match loaded {
                Loaded::Pinned { tokenizer, .. } => tokenizer,
                Loaded::Discovered(_) | Loaded::Missing => {
                    unreachable!("digest keys cannot contain a slash")
                }
            })
    }

    /// Only a local miss consumes a discovery permit.
    pub(super) async fn resolve(
        &self,
        catalog: &Arc<ModelCatalog>,
        id: &str,
        mode: super::Mode,
    ) -> Result<Arc<ResolvedModel>, ApiError> {
        self.resolve_with(catalog, id, mode, |catalog, repo| {
            HuggingFace(catalog).lookup(repo)
        })
        .await
    }

    async fn resolve_with(
        &self,
        catalog: &Arc<ModelCatalog>,
        id: &str,
        mode: super::Mode,
        lookup: impl FnOnce(&ModelCatalog, &str) -> Result<Option<ResolvedModel>, HubError>
            + Send
            + 'static,
    ) -> Result<Arc<ResolvedModel>, ApiError> {
        if !repository(id) {
            return Err(ApiError::Unknown);
        }
        let loaded = self
            .entries
            .try_get_with_by_ref(id, async {
                let permit = self
                    .loads
                    .clone()
                    .acquire_owned()
                    .await
                    .map_err(|_| ApiError::Internal)?;
                let catalog = catalog.clone();
                let repo = id.to_owned();
                spawn_blocking(move || {
                    let _permit = permit;
                    let Some(model) = lookup(&catalog, &repo).map_err(|_| ApiError::Unavailable)?
                    else {
                        return Ok(Loaded::Missing);
                    };
                    let retry = model.verification_pending().then(|| {
                        Arc::new(tokio::sync::Mutex::new(VerificationRetry::new(
                            Instant::now(),
                        )))
                    });
                    Ok::<_, ApiError>(Loaded::Discovered(Arc::new(Discovery {
                        initial: Arc::new(model),
                        verified: OnceLock::new(),
                        retry,
                    })))
                })
                .await
                .map_err(|_| ApiError::Unavailable)?
            })
            .await
            .map_err(|error| (*error).clone())?;
        match loaded {
            Loaded::Discovered(discovery) => discovery.resolve(catalog, &self.loads, mode).await,
            Loaded::Missing => Err(ApiError::Unknown),
            Loaded::Pinned { .. } => unreachable!("repository keys contain a slash"),
        }
    }

    // Moka otherwise only reclaims expired entries when there is traffic.
    pub async fn maintain(&self) {
        loop {
            tokio::time::sleep(Duration::from_secs(60)).await;
            self.entries.run_pending_tasks().await;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        engines::{count_chat_completions, Mode},
        App,
    };
    use serde_json::json;
    use stopdividingbyfour::ModelSpec;
    use stopdividingbyfour_tokenizers::resolver::Local;

    #[tokio::test]
    async fn discovery_retries_outages_but_caches_missing_repositories() {
        use std::sync::atomic::{AtomicUsize, Ordering};

        let catalog = Arc::new(ModelCatalog::read(ModelCatalog::bundled_dir()).unwrap());
        let cache = HfCache::new(PathBuf::new(), 1024, Duration::from_secs(900), 1);
        let calls = Arc::new(AtomicUsize::new(0));
        let resolve = || {
            let calls = calls.clone();
            cache.resolve_with(&catalog, "org/missing", Mode::Auto, move |_, _| {
                if calls.fetch_add(1, Ordering::Relaxed) == 0 {
                    return Err(std::io::Error::from(std::io::ErrorKind::TimedOut).into());
                }
                Ok(None)
            })
        };
        assert!(matches!(resolve().await, Err(ApiError::Unavailable)));
        assert!(matches!(resolve().await, Err(ApiError::Unknown)));
        assert!(matches!(resolve().await, Err(ApiError::Unknown)));
        assert_eq!(calls.load(Ordering::Relaxed), 2);
    }

    #[tokio::test]
    async fn discovered_images_count_once_before_and_after_verification() {
        let id = "llava-hf/llava-1.5-7b-hf";
        let catalog = ModelCatalog::read(ModelCatalog::bundled_dir()).unwrap();
        let cache = HfCache::new(PathBuf::new(), 1024, Duration::from_secs(60), 1);
        let mut initial = Local(&catalog)
            .bind(ModelSpec::text("cl100k_base").unwrap())
            .unwrap();
        initial.loaded = Some(
            hf::from_bytes(
                br#"{"model":{"type":"WordLevel","vocab":{"[UNK]":0},"unk_token":"[UNK]"}}"#,
            )
            .unwrap(),
        );
        let discovery = Arc::new(Discovery {
            initial: Arc::new(initial),
            verified: OnceLock::new(),
            retry: None,
        });
        cache
            .entries
            .insert(id.into(), Loaded::Discovered(discovery.clone()))
            .await;
        let app = App::new(
            catalog,
            cache,
            1,
            1024,
            Duration::from_secs(30),
            crate::Upstreams::default(),
        )
        .unwrap();
        let text = json!({"type":"text", "text":"hello"});
        let image = json!({"type":"image_url", "image_url":{
            "url":"data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJ"
        }});
        for (mode, tokenizer) in [(Mode::Exact, "cl100k_base"), (Mode::Estimate, "o200k_base")] {
            if mode == Mode::Estimate {
                let verified = Local(&app.catalog)
                    .bind(ModelSpec::text(tokenizer).unwrap())
                    .unwrap();
                discovery.verified.get_or_init(|| Arc::new(verified));
            }
            let mut counts = Vec::new();
            for content in [json!([text]), json!([text, image])] {
                let body = serde_json::from_value(json!({
                    "model": id, "messages": [{"role":"user", "content":content}]
                }))
                .unwrap();
                let permit = app.requests.clone().acquire_owned().await.unwrap();
                let result = count_chat_completions(&app, body, mode, permit)
                    .await
                    .ok()
                    .expect("discovered model supports images");
                assert_eq!(result.tokenizer, tokenizer);
                counts.push(result.count);
            }
            assert_eq!(counts[1] - counts[0], 576);
        }
    }

    #[test]
    fn shared_estimates_keep_model_specific_exact_pins() {
        let catalog = ModelCatalog::read(ModelCatalog::bundled_dir()).unwrap();
        for (model, filename) in [
            ("mistral-medium-2312", "tokenizer.model.v1"),
            (
                "mistral-large-2402",
                "mistral_instruct_tokenizer_240216.model.v2",
            ),
            (
                "codestral-2405",
                "mistral_instruct_tokenizer_240323.model.v3",
            ),
            (
                "pixtral-large-2411",
                "mistral_instruct_tokenizer_241114.model.v7",
            ),
            ("mistral-small-2409", "tekken_240718.json"),
            ("pixtral-12b-2409", "tekken_240911.json"),
            ("mistral-medium-3-5", "tekken.json"),
            ("mistralai/Devstral-Small-2505", "tekken.json"),
        ] {
            let pin = FilePin::from_sources(catalog.checkpoints(model)).unwrap();
            assert!(pin.urls[0].ends_with(filename), "{model}");
            assert_eq!(
                matches!(pin.format, Format::Tekken),
                filename.ends_with(".json")
            );
        }
    }

    #[test]
    fn verification_retries_back_off_from_each_failure_and_stay_bounded() {
        let mut now = Instant::now();
        let mut retry = VerificationRetry::new(now);
        for base in [5, 10, 20, 30, 30, 30] {
            let delay = retry.next.duration_since(now);
            assert!((Duration::from_secs(base)..=Duration::from_secs(2 * base)).contains(&delay));
            now = retry.next + Duration::from_secs(2);
            retry.failed(now);
        }
    }
}
