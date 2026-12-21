use stopdividingbyfour_registry::ModelId;

use crate::spec::{round, score_bytes};
use crate::{EstimateError, FEATURE_COUNT};

/// A model of total input tokens for a single nonempty user text message. The intercept
/// includes the provider's message framing.
#[derive(Debug)]
pub struct SingleUserEstimator<'a> {
    /// The provider model ID.
    pub id: ModelId<'a>,
    /// The segmentation algorithm its registry entry declares.
    pub family: stopdividingbyfour_registry::TokenizerFamily,
    /// One weight per feature, in [`crate::FEATURE_NAMES`] order.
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
