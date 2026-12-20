//! Shared tokenizer identity. The `catalog` feature also reads pinned tokenizer sources and
//! locates the trained weights shipped beside them.
//!
//! This crate is an implementation detail. For the public Rust API, add
//! [`litetok`](https://docs.rs/litetok/) with `cargo add litetok`.

#![cfg_attr(not(any(feature = "std", test)), no_std)]

extern crate alloc;

use alloc::borrow::ToOwned;
use core::fmt;

#[cfg(feature = "catalog")]
mod catalog;
mod error;
#[cfg(feature = "catalog")]
mod models;
#[cfg(feature = "catalog")]
pub use catalog::{Entry, Registry, Source, GENERATED, GENERATED_DIR, MANIFEST};
pub use error::{Error, Result};
#[cfg(feature = "catalog")]
pub use models::{CatalogEntry, LabelSource, ModelCatalog};

/// Segmentation algorithm used by a tokenizer, independent of its file format.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
#[cfg_attr(
    feature = "catalog",
    derive(serde::Deserialize, serde::Serialize),
    serde(rename_all = "lowercase")
)]
pub enum TokenizerFamily {
    /// Byte-pair encoding.
    Bpe,
    /// WordPiece, as in BERT.
    WordPiece,
    /// A unigram language model, as in SentencePiece.
    Unigram,
    /// Whole words looked up in a vocabulary.
    WordLevel,
    /// The provider exposes counts without identifying its segmentation algorithm.
    Unknown,
}

impl TokenizerFamily {
    /// The lowercase name manifests use, such as `"bpe"`.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Bpe => "bpe",
            Self::WordPiece => "wordpiece",
            Self::Unigram => "unigram",
            Self::WordLevel => "wordlevel",
            Self::Unknown => "unknown",
        }
    }
}

impl fmt::Display for TokenizerFamily {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl core::str::FromStr for TokenizerFamily {
    type Err = Error;

    fn from_str(name: &str) -> Result<Self> {
        [
            Self::Bpe,
            Self::WordPiece,
            Self::Unigram,
            Self::WordLevel,
            Self::Unknown,
        ]
        .into_iter()
        .find(|family| family.as_str() == name)
        .ok_or_else(|| Error::UnknownFamily(name.to_owned()))
    }
}

/// A tokenizer name, independent of whether a model has been trained for it.
#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct TokenizerId<'a>(&'a str);

impl<'a> TokenizerId<'a> {
    /// Accepts a name of lowercase letters, digits, `_`, `-` and `.`, other than `.` and `..`.
    /// A valid name is not necessarily registered.
    pub const fn new(name: &'a str) -> Option<Self> {
        let bytes = name.as_bytes();
        if matches!(bytes, b"" | b"." | b"..") {
            return None;
        }
        let mut i = 0;
        while i < bytes.len() {
            if !matches!(bytes[i], b'a'..=b'z' | b'0'..=b'9' | b'_' | b'-' | b'.') {
                return None;
            }
            i += 1;
        }
        Some(Self(name))
    }

    /// The name.
    pub const fn as_str(self) -> &'a str {
        self.0
    }
}

impl fmt::Display for TokenizerId<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn id_is_one_safe_filename_stem() {
        assert_eq!(TokenizerId::new("v2.a-b_c").unwrap().as_str(), "v2.a-b_c");
        for invalid in ["", ".", "..", "../new", "x/y", "A", "a b"] {
            assert!(TokenizerId::new(invalid).is_none());
        }
    }
}
