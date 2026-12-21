//! Feature extraction and token-count estimation shared by inference and training.
//!
//! This crate is an implementation detail. For the public Rust API, add
//! [`stopdividingbyfour`](https://docs.rs/stopdividingbyfour/) with `cargo add stopdividingbyfour`.

#![cfg_attr(not(any(feature = "std", test)), no_std)]

mod features;
mod prefix;
pub use prefix::PrefixEstimate;

use core::fmt;

use features::FeatureState;
pub use features::{features, FEATURE_COUNT, FEATURE_NAMES};
use stopdividingbyfour_registry::{EstimatorId, ModelId};

/// Why a fallible token-count estimate failed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EstimateError {
    /// Input (or accumulated prefix) exceeds `i32::MAX` bytes.
    TextTooLong,
    /// A single-user-message estimate was requested for empty text.
    EmptyMessage,
}

impl fmt::Display for EstimateError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::TextTooLong => f.write_str("text is longer than the estimator accepts"),
            Self::EmptyMessage => f.write_str("expected a nonempty user message"),
        }
    }
}

impl core::error::Error for EstimateError {}

#[inline]
fn check_len(len: usize) -> Result<(), EstimateError> {
    if len <= i32::MAX as usize {
        Ok(())
    } else {
        Err(EstimateError::TextTooLong)
    }
}

#[inline]
fn score_bytes(weights: &[f32; FEATURE_COUNT], bytes: &[u8]) -> Result<f64, EstimateError> {
    check_len(bytes.len())?;
    let mut state = FeatureState::default();
    state.append(bytes);
    Ok(f64::from(state.dot(weights)))
}

/// One estimator's model: a weight per feature. The `stopdividingbyfour-runtime` build script generates
/// the embedded ones; training builds them in memory, so it evaluates exactly the code that ships.
pub struct Spec<'a> {
    /// The estimator the weights belong to.
    pub id: EstimatorId<'a>,
    /// One weight per feature, in [`FEATURE_NAMES`] order.
    pub weights: [f32; FEATURE_COUNT],
}

impl<'a> Spec<'a> {
    /// Estimated token count for raw UTF-8 bytes, returning [`EstimateError::TextTooLong`]
    /// when `bytes` is longer than `i32::MAX` bytes.
    #[inline]
    pub fn try_estimate_bytes(&self, bytes: &[u8]) -> Result<usize, EstimateError> {
        check_len(bytes.len())?;
        if bytes.is_empty() {
            return Ok(0);
        }
        Ok(round(self.raw(bytes)))
    }

    /// Estimated token count for raw UTF-8 bytes.
    ///
    /// # Panics
    ///
    /// If `bytes` is longer than `i32::MAX` bytes.
    pub fn estimate_bytes(&self, bytes: &[u8]) -> usize {
        self.try_estimate_bytes(bytes)
            .expect("text is longer than the estimator accepts")
    }

    /// The unrounded model output, returning [`EstimateError::TextTooLong`] when `bytes` is
    /// longer than `i32::MAX` bytes.
    #[inline]
    pub fn try_raw(&self, bytes: &[u8]) -> Result<f64, EstimateError> {
        score_bytes(&self.weights, bytes)
    }

    /// The unrounded model output. Zero for empty input, which has no intercept.
    pub fn raw(&self, s: &[u8]) -> f64 {
        let mut state = FeatureState::default();
        state.append(s);
        self.predict_state(&state)
    }

    pub(crate) fn predict_state(&self, state: &FeatureState) -> f64 {
        f64::from(state.dot(&self.weights))
    }

    /// Starts an empty append-only estimate with this model.
    pub fn prefix(&'a self) -> PrefixEstimate<'a> {
        PrefixEstimate::new(self)
    }
}

impl PartialEq for Spec<'_> {
    fn eq(&self, other: &Self) -> bool {
        core::ptr::eq(self, other)
    }
}

impl Eq for Spec<'_> {}

impl core::hash::Hash for Spec<'_> {
    fn hash<H: core::hash::Hasher>(&self, state: &mut H) {
        self.id.hash(state);
    }
}

/// A model output as a count: half rounds up, within `1..=i32::MAX`.
fn round(e: f64) -> usize {
    if e >= 2_147_483_647.0 {
        i32::MAX as usize
    } else if e >= 1.0 {
        (e + 0.5) as i32 as usize
    } else {
        1
    }
}

/// A model of total input tokens for a single nonempty user text message. The intercept
/// includes the provider's message framing.
#[derive(Debug)]
pub struct SingleUserEstimator<'a> {
    /// The provider model ID.
    pub id: ModelId<'a>,
    /// The segmentation algorithm its registry entry declares.
    pub family: stopdividingbyfour_registry::TokenizerFamily,
    /// One weight per feature, in [`FEATURE_NAMES`] order.
    pub weights: [f32; FEATURE_COUNT],
}

impl SingleUserEstimator<'_> {
    #[doc(hidden)]
    pub fn raw(&self, text: &str) -> f64 {
        self.try_raw_bytes(text.as_bytes())
            .expect("text is longer than the estimator accepts")
    }

    /// The unrounded model output for raw UTF-8 bytes, returning [`EstimateError::TextTooLong`]
    /// when `bytes` is longer than `i32::MAX` bytes.
    #[inline]
    pub fn try_raw_bytes(&self, bytes: &[u8]) -> Result<f64, EstimateError> {
        score_bytes(&self.weights, bytes)
    }

    /// Estimated input tokens for one nonempty user message, returning [`EstimateError`] on
    /// empty input or input longer than `i32::MAX` bytes.
    #[inline]
    pub fn try_estimate(&self, text: &str) -> Result<usize, EstimateError> {
        self.try_estimate_bytes(text.as_bytes())
    }

    /// [`try_estimate`](Self::try_estimate) for raw UTF-8 bytes. Invalid sequences are counted
    /// byte by byte.
    #[inline]
    pub fn try_estimate_bytes(&self, bytes: &[u8]) -> Result<usize, EstimateError> {
        if bytes.is_empty() {
            return Err(EstimateError::EmptyMessage);
        }
        Ok(round(self.try_raw_bytes(bytes)?))
    }

    /// Estimated input tokens for one user message with default settings and no system prompt,
    /// tools or attachments. `None` for empty text, which is outside the calibrated request shape.
    pub fn estimate(&self, text: &str) -> Option<usize> {
        self.estimate_bytes(text.as_bytes())
    }

    /// [`estimate`](Self::estimate) for raw UTF-8 bytes. Invalid sequences are counted byte by byte.
    pub fn estimate_bytes(&self, bytes: &[u8]) -> Option<usize> {
        match self.try_estimate_bytes(bytes) {
            Ok(tokens) => Some(tokens),
            Err(EstimateError::EmptyMessage) => None,
            Err(EstimateError::TextTooLong) => panic!("text is longer than the estimator accepts"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fallible_estimate_apis_match_and_report_empty_message() {
        let mut weights = [0.0f32; FEATURE_COUNT];
        weights[0] = 1.0;
        weights[1] = 0.25;
        let spec = Spec {
            id: EstimatorId::new("test").unwrap(),
            weights,
        };
        assert_eq!(spec.try_estimate_bytes(b""), Ok(0));
        assert_eq!(
            spec.try_estimate_bytes(b"hello world"),
            Ok(spec.estimate_bytes(b"hello world"))
        );
        assert_eq!(spec.try_raw(b"hello world"), Ok(spec.raw(b"hello world")));

        let mut prefix = spec.prefix();
        assert_eq!(prefix.try_append("hello "), Ok(()));
        assert_eq!(prefix.try_append_bytes(b"world"), Ok(()));
        assert_eq!(prefix.estimate(), spec.estimate_bytes(b"hello world"));

        let request = SingleUserEstimator {
            id: ModelId::new("test-model").unwrap(),
            family: stopdividingbyfour_registry::TokenizerFamily::Bpe,
            weights,
        };
        assert_eq!(request.try_estimate(""), Err(EstimateError::EmptyMessage));
        assert_eq!(
            request.try_estimate("hello"),
            Ok(request.estimate("hello").unwrap())
        );
        assert_eq!(
            EstimateError::TextTooLong.to_string(),
            "text is longer than the estimator accepts"
        );
        assert_eq!(
            EstimateError::EmptyMessage.to_string(),
            "expected a nonempty user message"
        );
    }
}
