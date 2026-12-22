use std::{
    path::PathBuf,
    sync::{Arc, OnceLock},
    time::{Duration, Instant},
};

use crate::error::ApiError;
use moka::future::Cache;
use stopdividingbyfour::Countable;
use stopdividingbyfour_registry::{sources::repository, LabelSource, ModelCatalog, ModelRegistry};
use stopdividingbyfour_tokenizers::{
    fetch_from_mirrors,
    hf::{self, Error, Tokenizer},
    hub::HuggingFace,
    resolver::ResolvedModel,
};
use tokio::{sync::Semaphore, task::spawn_blocking};

#[derive(Clone)]
pub struct HfCounter(pub(super) Tokenizer);

impl HfCounter {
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
            match self.0.encode_into(text, &options, &mut tokens) {
                Ok(()) => total += tokens.len(),
                Err(err) => error = Some(err),
            }
        });
        if let Some(err) = error {
            return Err(err);
        }
        Ok(total)
    }
}

pub struct HfPin<'a> {
    pub sha256: &'a str,
    pub urls: Vec<String>,
}

impl<'a> HfPin<'a> {
    pub fn from_sources(sources: &'a [LabelSource]) -> Option<Self> {
        let LabelSource::HuggingFace { file, sha256, .. } = sources.first()? else {
            return None;
        };
        // Mistral's tekken.json uses a different schema from Hugging Face tokenizer.json.
        if !file.ends_with(".json") || file.rsplit('/').next() == Some("tekken.json") {
            return None;
        }
        let urls = sources
            .iter()
            .filter_map(|source| match source {
                LabelSource::HuggingFace {
                    repo,
                    revision,
                    file,
                    ..
                } => Some(format!(
                    "https://huggingface.co/{repo}/resolve/{revision}/{file}"
                )),
                _ => None,
            })
            .collect();
        Some(Self { sha256, urls })
    }
}

#[derive(Clone)]
enum Loaded {
    Pinned {
        tokenizer: Tokenizer,
        file_bytes: u32,
    },
    Discovered(Arc<Discovery>),
}

impl Loaded {
    fn weight(&self) -> u32 {
        match self {
            Self::Pinned { file_bytes, .. } => *file_bytes,
            Self::Discovered(discovery) => discovery.initial.file_bytes,
        }
    }
}

/// Exact counts can continue using the checkpoint during a metadata retry.
struct Discovery {
    initial: Arc<ResolvedModel>,
    verified: OnceLock<Arc<ResolvedModel>>,
    last_attempt: tokio::sync::Mutex<Instant>,
}

impl Discovery {
    async fn resolve(
        &self,
        catalog: &Arc<ModelCatalog>,
        loads: &Arc<Semaphore>,
        mode: super::Mode,
    ) -> Result<Arc<ResolvedModel>, ApiError> {
        if let Some(model) = self.verified.get() {
            return Ok(model.clone());
        }
        if mode != super::Mode::Estimate || !self.initial.verification_pending() {
            return Ok(self.initial.clone());
        }
        // Coalesce retries for the same revision without blocking other repositories.
        let mut attempted = self.last_attempt.lock().await;
        if let Some(model) = self.verified.get() {
            return Ok(model.clone());
        }
        if attempted.elapsed() < Duration::from_secs(5) {
            return Err(ApiError::Unavailable);
        }
        let permit = loads
            .clone()
            .acquire_owned()
            .await
            .map_err(|_| ApiError::Internal)?;
        let catalog = catalog.clone();
        let mut model = (*self.initial).clone();
        let result = spawn_blocking(move || {
            let _permit = permit;
            HuggingFace(&catalog).retry_verification(&mut model)?;
            Ok::<_, stopdividingbyfour_tokenizers::Error>(model)
        })
        .await;
        *attempted = Instant::now();
        let model = result
            .map_err(|_| ApiError::Unavailable)?
            .map_err(|_| ApiError::Unavailable)?;
        Ok(self.verified.get_or_init(|| Arc::new(model)).clone())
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
        if digest.len() != 64 || !digest.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err(Arc::new("invalid tokenizer digest".into()));
        }
        // Aliases and concurrent requests share one initialization. Failed loads can retry.
        self.entries
            .try_get_with_by_ref(digest, async {
                let permit = self.loads.clone().acquire_owned().await?;
                let directory = self.directory.clone();
                let digest = digest.to_owned();
                let urls: Vec<_> = urls.into_iter().collect();
                spawn_blocking(move || {
                    // Keep the permit until parsing finishes even if the client disconnects.
                    let _permit = permit;
                    let data = fetch_from_mirrors(&directory, &urls, &digest)?;
                    Ok(Loaded::Pinned {
                        tokenizer: hf::from_bytes(&data)?,
                        file_bytes: data.len().try_into()?,
                    })
                })
                .await?
            })
            .await
            .map(|loaded| match loaded {
                Loaded::Pinned { tokenizer, .. } => tokenizer,
                Loaded::Discovered(_) => unreachable!("digest keys cannot contain a slash"),
            })
    }

    /// Only a local miss consumes a discovery permit.
    pub(super) async fn resolve(
        &self,
        catalog: &Arc<ModelCatalog>,
        id: &str,
        mode: super::Mode,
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
                    let model = HuggingFace(&catalog)
                        .lookup(&repo)
                        .map_err(|_| ApiError::Unavailable)?
                        .ok_or(ApiError::Unknown)?;
                    Ok::<_, ApiError>(Loaded::Discovered(Arc::new(Discovery {
                        initial: Arc::new(model),
                        verified: OnceLock::new(),
                        last_attempt: tokio::sync::Mutex::new(Instant::now()),
                    })))
                })
                .await
                .map_err(|_| ApiError::Unavailable)?
            })
            .await
            .map_err(|error| (*error).clone())?;
        match loaded {
            Loaded::Discovered(discovery) => discovery.resolve(catalog, &self.loads, mode).await,
            Loaded::Pinned { .. } => unreachable!("repository keys contain a slash"),
        }
    }

    pub async fn load(&self, pin: HfPin<'_>) -> Result<HfCounter, Arc<Error>> {
        self.get(pin.sha256, pin.urls).await.map(HfCounter)
    }

    // Moka otherwise only reclaims expired entries when there is traffic.
    pub async fn maintain(&self) {
        loop {
            tokio::time::sleep(Duration::from_secs(60)).await;
            self.entries.run_pending_tasks().await;
        }
    }
}
