//! Verified tokenizer files and raw-text encoding shared by training and serving.

pub mod hf;
pub mod hub;
pub mod resolver;
mod tekken;
pub use tekken::{tekken, Tekken};
pub mod tiktoken;

use std::{fs, io::Write, path::Path, time::Duration};

use sha2::{Digest, Sha256};
use ureq::{typestate::WithoutBody, RequestBuilder};

pub use hf::count_raw;
pub use tiktoken::{encoding as tiktoken, CoreBPE, Encoding};

const PINNED_LIMIT: u64 = 1 << 30;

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

impl Error {
    /// The URL and HTTP status of a request that the server refused.
    pub fn status(&self) -> Option<(&str, u16)> {
        match self {
            Self::Fetch {
                url,
                source: ureq::Error::StatusCode(status),
            } => Some((url, *status)),
            _ => None,
        }
    }
}

/// Try another mirror when a repository is unavailable or serves the wrong file.
pub fn fetch_from_mirrors(cache: &Path, urls: &[String], sha256: &str) -> Result<Vec<u8>, Error> {
    try_mirrors(urls, |url| fetch(cache, url, sha256))
}

fn try_mirrors(
    urls: &[String],
    mut fetch: impl FnMut(&str) -> Result<Vec<u8>, Error>,
) -> Result<Vec<u8>, Error> {
    let Some((last, others)) = urls.split_last() else {
        return Err(std::io::Error::from(std::io::ErrorKind::InvalidInput).into());
    };
    for url in others {
        // Stop on timeouts so one load permit cannot be tied up for 120 s per mirror.
        match fetch(url) {
            Err(
                Error::DigestMismatch { .. }
                | Error::Fetch {
                    source: ureq::Error::StatusCode(401 | 403 | 404 | 500..=599),
                    ..
                },
            ) => continue,
            result => return result,
        }
    }
    fetch(last)
}

/// Read a registry-pinned file, atomically replacing missing or corrupt cache entries.
fn fetch(cache: &Path, url: &str, sha256: &str) -> Result<Vec<u8>, Error> {
    let path = cache.join(sha256);
    if let Ok(data) = fs::read(&path) {
        if verify(&data, url, sha256).is_ok() {
            return Ok(data);
        }
    }
    let data = hub::download(url, PINNED_LIMIT, pinned_timeouts)?;
    verify(&data, url, sha256)?;
    fs::create_dir_all(cache)?;
    let mut tmp = tempfile::NamedTempFile::new_in(cache)?;
    tmp.write_all(&data)?;
    tmp.persist(path).map_err(|e| e.error)?;
    Ok(data)
}

/// Leaves enough time to download a large file on a slow connection.
pub fn pinned_timeouts(request: RequestBuilder<WithoutBody>) -> RequestBuilder<WithoutBody> {
    request
        .config()
        .timeout_global(Some(Duration::from_secs(120)))
        .timeout_connect(Some(Duration::from_secs(10)))
        .timeout_per_read(Some(Duration::from_secs(15)))
        .build()
}

fn verify(data: &[u8], url: &str, sha256: &str) -> Result<(), Error> {
    let actual = format!("{:x}", Sha256::digest(data));
    if actual != sha256 {
        return Err(Error::DigestMismatch {
            url: url.to_owned(),
            actual,
            expected: sha256.to_owned(),
        });
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fetch_error(source: ureq::Error) -> Error {
        Error::Fetch {
            url: "first".into(),
            source,
        }
    }

    #[test]
    fn unavailable_or_incorrect_mirrors_fall_back_in_order() {
        let urls = ["missing", "unavailable", "corrupt", "valid", "unused"].map(String::from);
        let mut attempts = Vec::new();
        let data = try_mirrors(&urls, |url| {
            attempts.push(url.to_owned());
            match url {
                "missing" => Err(fetch_error(ureq::Error::StatusCode(404))),
                "unavailable" => Err(fetch_error(ureq::Error::StatusCode(503))),
                "corrupt" => Err(Error::DigestMismatch {
                    url: url.into(),
                    actual: "wrong".into(),
                    expected: "pinned".into(),
                }),
                "valid" => Ok(b"verified".to_vec()),
                _ => panic!("unexpected mirror {url}"),
            }
        })
        .unwrap();
        assert_eq!(attempts, urls[..4]);
        assert_eq!(data, b"verified");
    }

    #[test]
    fn timeout_rate_limit_and_local_failures_stop_immediately() {
        let urls = ["first", "second"].map(String::from);
        for error in [
            fetch_error(ureq::Error::Timeout(ureq::Timeout::Global)),
            fetch_error(ureq::Error::Timeout(ureq::Timeout::Connect)),
            fetch_error(ureq::Error::Timeout(ureq::Timeout::PerRead)),
            fetch_error(ureq::Error::StatusCode(429)),
            Error::Io(std::io::ErrorKind::PermissionDenied.into()),
            Error::InvalidHubToken,
        ] {
            let expected = error.to_string();
            let mut first = Some(error);
            let result = try_mirrors(&urls, |url| {
                assert_eq!(url, "first");
                Err(first.take().unwrap())
            });
            assert_eq!(result.unwrap_err().to_string(), expected);
        }
    }
}
