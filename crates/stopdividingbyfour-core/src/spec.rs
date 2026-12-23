use stopdividingbyfour_registry::EstimatorId;

use crate::features::{FeatureState, FEATURE_COUNT};
use crate::{EstimateError, PrefixEstimate};

#[inline]
pub(crate) fn check_len(len: usize) -> Result<(), EstimateError> {
    if len <= i32::MAX as usize {
        Ok(())
    } else {
        Err(EstimateError::TextTooLong)
    }
}

#[inline]
pub(crate) fn score_bytes(
    weights: &[f32; FEATURE_COUNT],
    bytes: &[u8],
) -> Result<f64, EstimateError> {
    check_len(bytes.len())?;
    let mut state = FeatureState::default();
    state.append(bytes);
    Ok(f64::from(state.dot(weights)))
}

/// A model output as a count: half rounds up, within `1..=i32::MAX`.
pub(crate) fn round(e: f64) -> usize {
    if e >= 2_147_483_647.0 {
        i32::MAX as usize
    } else if e >= 1.0 {
        (e + 0.5) as i32 as usize
    } else {
        1
    }
}

/// The complete linear-v1 contract includes extraction, pair scores, f32
/// accumulation, input boundaries and rounding. Change its ID when semantics change.
#[derive(Debug, Clone, Copy)]
pub struct LinearV1Weights([f32; 23]);

impl LinearV1Weights {
    pub const CONTRACT: &'static str = "linear-v1";

    pub const fn new(values: [f32; 23]) -> Option<Self> {
        let mut i = 0;
        while i < values.len() {
            if !values[i].is_finite() {
                return None;
            }
            i += 1;
        }
        Some(Self(values))
    }

    pub fn bits(&self) -> [u32; 23] {
        self.0.map(f32::to_bits)
    }
}

impl core::ops::Deref for LinearV1Weights {
    type Target = [f32; FEATURE_COUNT];

    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

/// One estimator's model: a weight per feature. The `stopdividingbyfour-runtime` build script generates
/// the embedded ones; training builds them in memory, so it evaluates exactly the code that ships.
#[derive(Clone, Copy)]
pub struct Spec<'a> {
    /// The estimator the weights belong to.
    pub id: EstimatorId<'a>,
    /// One weight per feature, in [`crate::FEATURE_NAMES`] order.
    pub weights: LinearV1Weights,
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
        self.id == other.id && self.weights.bits() == other.weights.bits()
    }
}

impl Eq for Spec<'_> {}

impl core::hash::Hash for Spec<'_> {
    fn hash<H: core::hash::Hasher>(&self, state: &mut H) {
        self.id.hash(state);
    }
}
