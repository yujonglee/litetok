use crate::{features::FeatureState, EstimateError, Spec};

/// Fixed-size state for estimating a growing UTF-8 string with one tokenizer. Cloning creates
/// an independent checkpoint, including run state.
#[derive(Clone)]
pub struct PrefixEstimate<'a> {
    spec: &'a Spec<'a>,
    features: FeatureState,
    bytes: usize,
}

impl<'a> PrefixEstimate<'a> {
    /// Starts an empty prefix for `spec`.
    pub fn new(spec: &'a Spec<'a>) -> Self {
        Self {
            spec,
            features: FeatureState::default(),
            bytes: 0,
        }
    }

    /// Extends this prefix with the exact next text, returning [`EstimateError::TextTooLong`]
    /// without mutating state if the accumulated text would exceed `i32::MAX` bytes.
    #[inline]
    pub fn try_append(&mut self, suffix: &str) -> Result<(), EstimateError> {
        self.try_append_bytes(suffix.as_bytes())
    }

    /// Extends this prefix with the exact next UTF-8 bytes, returning [`EstimateError::TextTooLong`]
    /// without mutating state if the accumulated text would exceed `i32::MAX` bytes. Invalid
    /// sequences are counted byte by byte, and so is a sequence split between two calls.
    #[inline]
    pub fn try_append_bytes(&mut self, s: &[u8]) -> Result<(), EstimateError> {
        if s.len() > i32::MAX as usize - self.bytes {
            return Err(EstimateError::TextTooLong);
        }
        self.features.append(s);
        self.bytes += s.len();
        Ok(())
    }

    /// Extends this prefix with the exact next text, including any separators.
    ///
    /// # Panics
    ///
    /// If the accumulated text would exceed `i32::MAX` bytes.
    pub fn append(&mut self, suffix: &str) {
        self.append_bytes(suffix.as_bytes());
    }

    /// Extends this prefix with the exact next UTF-8 bytes. Invalid sequences are counted byte
    /// by byte, and so is a sequence split between two calls.
    ///
    /// # Panics
    ///
    /// If the accumulated text would exceed `i32::MAX` bytes.
    pub fn append_bytes(&mut self, s: &[u8]) {
        self.try_append_bytes(s)
            .expect("text is longer than the estimator accepts");
    }

    /// UTF-8 byte length represented by this checkpoint.
    pub fn byte_len(&self) -> usize {
        self.bytes
    }

    /// Estimated token count for all text appended so far, the same as a one-shot estimate of it.
    pub fn estimate(&self) -> usize {
        if self.bytes == 0 {
            return 0;
        }
        crate::spec::round(self.spec.predict_state(&self.features))
    }
}
