use std::{path::PathBuf, sync::Arc, time::Duration};

use moka::future::Cache;
use stopdividingbyfour::Countable;
use stopdividingbyfour_registry::LabelSource;
use stopdividingbyfour_tokenizers::{
    fetch_from_mirrors,
    hf::{self, Error, Tokenizer},
};
use tokio::{sync::Semaphore, task::spawn_blocking};

#[derive(Clone)]
pub struct HfCounter(Tokenizer);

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
struct Loaded {
    tokenizer: Tokenizer,
    file_bytes: u32,
}

/// Lazy, SHA-256-verified Moka cache of parsed Hugging Face `tokenizers::Tokenizer` instances.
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
            .weigher(|_: &String, value: &Loaded| value.file_bytes)
            .time_to_idle(idle)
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
                    Ok(Loaded {
                        tokenizer: hf::from_bytes(&data)?,
                        file_bytes: data.len().try_into()?,
                    })
                })
                .await?
            })
            .await
            .map(|loaded| loaded.tokenizer)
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
