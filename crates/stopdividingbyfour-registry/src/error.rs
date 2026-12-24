use alloc::string::String;
#[cfg(feature = "catalog")]
use std::{io, path::PathBuf};

/// A result that fails with [`Error`].
pub type Result<T, E = Error> = core::result::Result<T, E>;

/// Why a family name or a registry directory was rejected.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// A name that is not a tokenizer family.
    #[error(
        "unknown tokenizer family {0:?}; expected bpe, wordpiece, unigram, wordlevel or unknown"
    )]
    UnknownFamily(String),
    /// A registry file or directory could not be read.
    #[cfg(feature = "catalog")]
    #[error("{}: {source}", path.display())]
    Io {
        /// The file or directory.
        path: PathBuf,
        /// The read error.
        source: io::Error,
    },
    /// A registry directory whose name is not a valid tokenizer ID.
    #[cfg(feature = "catalog")]
    #[error("invalid tokenizer ID in {}", path.display())]
    InvalidId {
        /// The directory.
        path: PathBuf,
    },
    /// A manifest that is not valid TOML or does not have the expected fields.
    #[cfg(feature = "catalog")]
    #[error("{}: {source}", path.display())]
    Toml {
        /// The manifest.
        path: PathBuf,
        /// The parse error.
        source: toml::de::Error,
    },
    /// A raw-text fit that breaks a rule of the lock, lacks count evidence or is missing.
    #[cfg(feature = "catalog")]
    #[error("raw-text fit of {tokenizer}: {reason}")]
    InvalidFit {
        /// The tokenizer whose fit is invalid or missing.
        tokenizer: String,
        /// The rule it breaks.
        reason: &'static str,
    },
    /// A catalog model cannot bind to the compiled request estimator.
    #[cfg(feature = "catalog")]
    #[error("request model {0:?} cannot bind to the compiled estimators")]
    UncompiledRequestModel(String),
    /// A model ID or prefix that two family files or sources declare.
    #[cfg(feature = "catalog")]
    #[error("{}: model ID or prefix {model:?} is already declared for {other}", path.display())]
    DuplicateModel {
        /// The family file that was read last.
        path: PathBuf,
        /// The model ID or prefix.
        model: String,
        /// The tokenizer that declared it first.
        other: String,
    },
    /// A manifest that parses but breaks a registry rule.
    #[cfg(feature = "catalog")]
    #[error("{}: {reason}", path.display())]
    Manifest {
        /// The manifest.
        path: PathBuf,
        /// The rule it breaks.
        reason: &'static str,
    },
}
