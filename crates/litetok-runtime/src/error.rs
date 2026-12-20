use alloc::{string::String, vec::Vec};

use crate::Tokenizer;

/// A result that fails with [`Error`].
pub type Result<T, E = Error> = core::result::Result<T, E>;

/// Why a tokenizer lookup or an exact count failed.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum Error {
    /// Returned by [`Tokenizer::from_name`] for a name that is not in the registry.
    #[error("unknown tokenizer {name:?}; supported: {}", supported(|_| true))]
    UnknownTokenizer {
        /// The name that was asked for.
        name: String,
    },
    /// Returned by [`Tokenizer::from_model`] for a model ID that is not in the catalog.
    #[error("unknown model {name:?}")]
    UnknownModel {
        /// The model ID that was asked for.
        name: String,
    },
    /// Returned by [`Tokenizer::from_model`] when a model's tokenizer is not compiled into this
    /// build.
    #[error("model {model:?} uses tokenizer {tokenizer:?}, which this build does not include")]
    UnsupportedTokenizer {
        /// The model ID that was asked for.
        model: String,
        /// The tokenizer ID the model resolved to.
        tokenizer: &'static str,
    },
    /// Returned by [`Tokenizer::encode`] and [`Tokenizer::count_exact`] for a tokenizer without
    /// a bundled vocabulary.
    #[cfg(feature = "exact")]
    #[error(
        "tokenizer {name:?} has no exact encoder; supported: {}",
        supported(Tokenizer::supports_exact)
    )]
    ExactUnavailable {
        /// The tokenizer's name.
        name: &'static str,
    },
}

impl Error {
    /// The tokenizer or model name that was asked for.
    pub fn name(&self) -> &str {
        match self {
            Self::UnknownTokenizer { name } | Self::UnknownModel { name } => name,
            Self::UnsupportedTokenizer { model, .. } => model,
            #[cfg(feature = "exact")]
            Self::ExactUnavailable { name } => name,
        }
    }
}

fn supported(keep: fn(Tokenizer) -> bool) -> String {
    Tokenizer::all()
        .filter(|&t| keep(t))
        .map(Tokenizer::name)
        .collect::<Vec<_>>()
        .join(", ")
}
