//! Shared tokenizer identity. The `catalog` feature also reads pinned tokenizer sources and
//! locates the trained weights shipped beside them.
//!
//! This crate is an implementation detail. For the public Rust API, add
//! [`stopdividingbyfour`](https://docs.rs/stopdividingbyfour/) with `cargo add stopdividingbyfour`.

#![cfg_attr(not(any(feature = "std", test)), no_std)]

extern crate alloc;

use alloc::borrow::ToOwned;
use core::fmt;

mod boundary;
#[cfg(feature = "catalog")]
mod catalog;
mod error;
mod id;
#[cfg(feature = "catalog")]
mod models;
pub use boundary::{EstimatorAssignment, ModelResolver};
#[cfg(feature = "catalog")]
pub use catalog::{Entry, Registry, Source, GENERATED, GENERATED_DIR, MANIFEST};
pub use error::{Error, Result};
pub use id::{EstimatorId, ModelId, TokenizerId};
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
