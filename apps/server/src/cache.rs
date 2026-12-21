use std::{path::PathBuf, sync::Arc, time::Duration};

use moka::future::Cache;
use stopdividingbyfour_tokenizers::fetch_from_mirrors;
use tokenizers::Tokenizer;
use tokio::{sync::Semaphore, task::spawn_blocking};

#[derive(Clone)]
struct Loaded {
    tokenizer: Tokenizer,
    file_bytes: u32,
}

pub struct TokenizerCache {
    directory: PathBuf,
    entries: Cache<String, Loaded>,
    loads: Arc<Semaphore>,
}

impl TokenizerCache {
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
    ) -> Result<Tokenizer, Arc<tokenizers::Error>> {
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
                        tokenizer: tokenizers::from_bytes(&data)?,
                        file_bytes: data.len().try_into()?,
                    })
                })
                .await?
            })
            .await
            .map(|loaded| loaded.tokenizer)
    }

    // Moka otherwise only reclaims expired entries when there is traffic.
    pub async fn maintain(&self) {
        loop {
            tokio::time::sleep(Duration::from_secs(60)).await;
            self.entries.run_pending_tasks().await;
        }
    }
}
