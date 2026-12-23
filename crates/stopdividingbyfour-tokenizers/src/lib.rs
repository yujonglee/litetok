//! Verified tokenizer files and raw-text encoding shared by training and serving.

pub mod hf;
pub mod hub;
pub mod resolver;
mod tekken;
pub use tekken::{tekken, Tekken};
pub mod tiktoken;

use std::{fs, io::Write, path::Path, time::Duration};

use sha2::{Digest, Sha256};

pub use hf::{count_raw, raw_options};
pub use tiktoken::{encoding as tiktoken, CoreBPE, Encoding};

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("invalid Tekken vocabulary: {0}")]
    Tekken(String),
    #[error("invalid Hugging Face repository or revision")]
    InvalidCheckpoint,
    #[error("Hugging Face discovery requires a public, ungated repository")]
    RestrictedCheckpoint,
    #[error("invalid HF_TOKEN header value")]
    InvalidHubToken,
    #[error(transparent)]
    Json(#[from] serde_json::Error),
    #[error("invalid tokenizer: {0}")]
    Tokenizer(#[from] hf::Error),
    #[error(transparent)]
    Io(#[from] std::io::Error),
    #[error("{url}: {source}")]
    Fetch { url: String, source: ureq::Error },
    #[error("{url}: sha256 {actual}, registry pins {expected}")]
    DigestMismatch {
        url: String,
        actual: String,
        expected: String,
    },
}

/// Try another pin for the same file when a repository is private or unavailable.
pub fn fetch_from_mirrors(cache: &Path, urls: &[String], sha256: &str) -> Result<Vec<u8>, Error> {
    let Some((last, others)) = urls.split_last() else {
        return Err(std::io::Error::from(std::io::ErrorKind::InvalidInput).into());
    };
    for url in others {
        match fetch(cache, url, sha256) {
            Err(Error::Fetch {
                source: ureq::Error::StatusCode(401 | 403 | 404),
                ..
            }) => continue,
            result => return result,
        }
    }
    fetch(cache, last, sha256)
}

/// Read a registry-pinned file, atomically replacing missing or corrupt cache entries.
pub fn fetch(cache: &Path, url: &str, sha256: &str) -> Result<Vec<u8>, Error> {
    let path = cache.join(sha256);
    if let Ok(data) = fs::read(&path) {
        if format!("{:x}", Sha256::digest(&data)) == sha256 {
            return Ok(data);
        }
    }
    let fetch_error = |source| Error::Fetch {
        url: url.to_owned(),
        source,
    };
    let data = hub::get(url)?
        .header("User-Agent", "stopdividingbyfour")
        .config()
        .timeout_global(Some(Duration::from_secs(120)))
        .timeout_connect(Some(Duration::from_secs(10)))
        .timeout_per_read(Some(Duration::from_secs(15)))
        .build()
        .call()
        .map_err(fetch_error)?
        .body_mut()
        .with_config()
        .limit(1 << 30)
        .read_to_vec()
        .map_err(fetch_error)?;
    let actual = format!("{:x}", Sha256::digest(&data));
    if actual != sha256 {
        return Err(Error::DigestMismatch {
            url: url.to_owned(),
            actual,
            expected: sha256.to_owned(),
        });
    }
    fs::create_dir_all(cache)?;
    let mut tmp = tempfile::NamedTempFile::new_in(cache)?;
    tmp.write_all(&data)?;
    tmp.persist(path).map_err(|e| e.error)?;
    Ok(data)
}
