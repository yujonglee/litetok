//! The checked operations every language binding exposes, so `stopdividingbyfour-pyo3`, `stopdividingbyfour-napi` and
//! any other binding validate the same way and report the same messages. A binding wraps
//! [`Error`] in its own type to convert it into the host language's exception.
//!
//! Text is UTF-8, as a string or as bytes. In bytes, invalid sequences are counted byte by byte.

use alloc::{format, string::String, vec::Vec};

use crate::Tokenizer;
#[cfg(feature = "estimate")]
use crate::{
    request_estimator, request_estimators, EstimateError, PrefixEstimate, SingleUserEstimator,
};

/// A result that fails with a binding [`Error`].
pub type Result<T, E = Error> = core::result::Result<T, E>;

/// Every error a binding reports.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum Error {
    /// An unknown tokenizer, or a tokenizer without an exact encoder.
    #[error(transparent)]
    Runtime(#[from] crate::Error),
    /// A text longer than `i32::MAX` bytes, which the estimator cannot index.
    #[error("text is longer than the estimator accepts")]
    TextTooLong,
    /// No single-user-message estimator has this provider model ID.
    #[error("unknown single-user-message model {0:?}")]
    UnknownModel(String),
    /// A single-user-message estimate was asked for empty text.
    #[error("expected a nonempty user message")]
    EmptyMessage,
    /// Bytes that are not UTF-8 were passed for exact encoding, which has no lenient reading.
    #[error("text is not valid UTF-8")]
    InvalidUtf8,
}

#[cfg(feature = "estimate")]
impl From<EstimateError> for Error {
    #[inline]
    fn from(err: EstimateError) -> Self {
        match err {
            EstimateError::TextTooLong => Self::TextTooLong,
            EstimateError::EmptyMessage => Self::EmptyMessage,
        }
    }
}

/// Names of every compiled-in tokenizer, sorted.
pub fn tokenizers() -> Vec<&'static str> {
    Tokenizer::all().map(Tokenizer::name).collect()
}

/// How a binding prints a tokenizer: `Tokenizer("o200k_base")`.
pub fn repr(tokenizer: Tokenizer) -> String {
    format!("Tokenizer({:?})", tokenizer.name())
}

/// Estimated token count for text, without special tokens.
#[cfg(feature = "estimate")]
#[inline]
pub fn count_estimate(tokenizer: Tokenizer, text: impl AsRef<[u8]>) -> Result<usize> {
    Ok(tokenizer.try_count_estimate_bytes(text.as_ref())?)
}

/// The token IDs for text passed as UTF-8 bytes.
#[cfg(feature = "exact")]
#[inline]
pub fn encode(tokenizer: Tokenizer, text: &[u8]) -> Result<Vec<u32>> {
    let text = core::str::from_utf8(text).map_err(|_| Error::InvalidUtf8)?;
    Ok(tokenizer.encode(text)?)
}

/// Exact token count for text passed as UTF-8 bytes: the length of [`encode`].
#[cfg(feature = "exact")]
#[inline]
pub fn count_exact(tokenizer: Tokenizer, text: &[u8]) -> Result<usize> {
    let text = core::str::from_utf8(text).map_err(|_| Error::InvalidUtf8)?;
    Ok(tokenizer.count_exact(text)?)
}

/// Appends `suffix` to an append-only estimate, keeping its total length within the estimator's limit.
#[cfg(feature = "estimate")]
#[inline]
pub fn append(prefix: &mut PrefixEstimate, suffix: impl AsRef<[u8]>) -> Result<()> {
    Ok(prefix.try_append_bytes(suffix.as_ref())?)
}

/// Estimated input tokens of one nonempty user message for a resolved single-user estimator.
#[cfg(feature = "estimate")]
#[inline]
pub fn estimate_single_user_with(
    estimator: &SingleUserEstimator<'_>,
    text: impl AsRef<[u8]>,
) -> Result<usize> {
    Ok(estimator.try_estimate_bytes(text.as_ref())?)
}

/// Estimated input tokens of one nonempty user message for a calibrated provider model.
#[cfg(feature = "estimate")]
#[inline]
pub fn estimate_single_user(model: &str, text: impl AsRef<[u8]>) -> Result<usize> {
    let estimator =
        request_estimator(model).ok_or_else(|| Error::UnknownModel(String::from(model)))?;
    estimate_single_user_with(estimator, text)
}

/// Provider model IDs with single-user-message estimates.
#[cfg(feature = "estimate")]
pub fn request_models() -> Vec<&'static str> {
    request_estimators()
        .iter()
        .map(|model| model.id.as_str())
        .collect()
}
