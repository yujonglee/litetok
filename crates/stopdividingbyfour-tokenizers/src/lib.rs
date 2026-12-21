//! Verified tokenizer files and raw-text encoding shared by training and serving.

use std::{fs, io::Write, path::Path, time::Duration};

use sha2::{Digest, Sha256};
pub use tiktoken_rs::CoreBPE;
use tokenizers::{EncodeOptions, Tokenizer};

#[derive(Debug, thiserror::Error)]
pub enum Error {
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
    let data = ureq::get(url)
        .header("User-Agent", "stopdividingbyfour")
        .config()
        .timeout_global(Some(Duration::from_secs(120)))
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

/// Looks up a built-in `tiktoken-rs` BPE encoding by name.
pub fn tiktoken(encoding: &str) -> Option<&'static CoreBPE> {
    match encoding {
        "cl100k_base" => Some(tiktoken_rs::cl100k_base_singleton()),
        "o200k_base" => Some(tiktoken_rs::o200k_base_singleton()),
        "o200k_harmony" => Some(tiktoken_rs::o200k_harmony_singleton()),
        "p50k_base" => Some(tiktoken_rs::p50k_base_singleton()),
        "p50k_edit" => Some(tiktoken_rs::p50k_edit_singleton()),
        "r50k_base" | "gpt2" => Some(tiktoken_rs::r50k_base_singleton()),
        _ => None,
    }
}

/// Count literal special-token strings as text, independent of the checkpoint's defaults.
pub fn raw_options() -> EncodeOptions {
    EncodeOptions::no_specials()
        .with_encode_special_tokens(true)
        .without_truncation()
        .without_padding()
}

pub fn count_raw(tokenizer: &Tokenizer, text: &str) -> tokenizers::Result<usize> {
    let mut tokens = Vec::new();
    tokenizer.encode_into(text, &raw_options(), &mut tokens)?;
    Ok(tokens.len())
}
