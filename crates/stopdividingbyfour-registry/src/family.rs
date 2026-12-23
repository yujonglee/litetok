use alloc::borrow::ToOwned;
use core::fmt;
use strum::VariantArray;

use crate::{Error, Result};

/// Named vocabularies available in the SDK with all exact encoders enabled.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum BuiltInEncoding {
    Cl100kBase,
    O200kBase,
}

impl BuiltInEncoding {
    pub fn from_name(name: &str) -> Option<Self> {
        match name {
            "cl100k_base" => Some(Self::Cl100kBase),
            "o200k_base" => Some(Self::O200kBase),
            _ => None,
        }
    }
}

/// Segmentation algorithm used by a tokenizer, independent of its file format.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq, VariantArray)]
#[cfg_attr(
    feature = "wire",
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
        Self::VARIANTS
            .iter()
            .copied()
            .find(|family| family.as_str() == name)
            .ok_or_else(|| Error::UnknownFamily(name.to_owned()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn family_names_round_trip() {
        for &family in TokenizerFamily::VARIANTS {
            assert_eq!(family.as_str().parse::<TokenizerFamily>().unwrap(), family);
        }
    }
}
