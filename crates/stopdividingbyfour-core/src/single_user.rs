use stopdividingbyfour_registry::ModelId;

use crate::features::FeatureState;
use crate::spec::{round, score_bytes};
use crate::{EstimateError, FEATURE_COUNT, FEATURE_NAMES};

/// A model of total input tokens for a single nonempty user text message. The intercept
/// includes the provider's message framing.
#[derive(Clone, Copy, Debug)]
pub struct SingleUserEstimator<'a> {
    /// The provider model whose counts trained the weights.
    pub id: ModelId<'a>,
    /// The segmentation algorithm its registry entry declares.
    pub family: stopdividingbyfour_registry::TokenizerFamily,
    /// One weight per feature, in [`crate::FEATURE_NAMES`] order.
    pub weights: crate::LinearV1Weights,
    /// Immutable provenance of the request totals used for this fit.
    pub source_sha256: &'a str,
    pub trained: stopdividingbyfour_registry::TrainedFrame,
}

impl SingleUserEstimator<'_> {
    /// Starts an estimate of one request made of several texts, which share a single intercept.
    pub fn joint(&self) -> JointEstimate<'_> {
        JointEstimate {
            weights: &self.weights,
            features: FeatureState::default(),
            bytes: 0,
        }
    }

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

const _: () = assert!(matches!(FEATURE_NAMES[0].as_bytes(), b"bias"));

/// A [`SingleUserEstimator`] applied to several texts of one request. With one nonempty text,
/// [`total`](Self::total) equals [`SingleUserEstimator::estimate`].
#[derive(Clone)]
pub struct JointEstimate<'a> {
    weights: &'a [f32; FEATURE_COUNT],
    features: FeatureState,
    bytes: usize,
}

impl JointEstimate<'_> {
    /// Adds one text, returning [`EstimateError::TextTooLong`] without changing the estimate if
    /// the texts would exceed `i32::MAX` bytes in total.
    pub fn try_add(&mut self, text: &str) -> Result<(), EstimateError> {
        self.try_add_bytes(text.as_bytes())
    }

    /// [`try_add`](Self::try_add) for raw UTF-8 bytes. Invalid sequences are counted byte by byte.
    pub fn try_add_bytes(&mut self, bytes: &[u8]) -> Result<(), EstimateError> {
        if bytes.len() > i32::MAX as usize - self.bytes {
            return Err(EstimateError::TextTooLong);
        }
        self.features.append(bytes);
        self.features.end_text();
        self.bytes += bytes.len();
        Ok(())
    }

    /// Tokens for the texts and the request's framing.
    pub fn total(&self) -> usize {
        if self.bytes == 0 {
            return self.framing();
        }
        round(f64::from(self.features.dot(self.weights)))
    }

    /// Tokens for the request's framing alone: the whole tokens of the intercept. Its fraction
    /// counts toward the text, so that rounding it up cannot leave a short text with none.
    pub fn framing(&self) -> usize {
        (self.weights[0] as usize).max(1)
    }
}
