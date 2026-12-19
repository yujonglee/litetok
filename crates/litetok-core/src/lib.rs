//! Feature extraction and token-count estimation shared by inference and training.
//!
//! This crate is an implementation detail. For the public Rust API, add
//! [`litetok`](https://docs.rs/litetok/) with `cargo add litetok`.

#![cfg_attr(not(any(feature = "std", test)), no_std)]

mod features;
mod prefix;
pub use prefix::PrefixEstimate;

pub use features::{features, FEATURE_COUNT, FEATURE_NAMES};
use litetok_registry::TokenizerId;

/// One tokenizer's model: a weight per feature. The `litetok-runtime` build script generates
/// the embedded ones; training builds them in memory, so it evaluates exactly the code that ships.
pub struct Spec<'a> {
    /// The tokenizer the weights were trained for.
    pub id: TokenizerId<'a>,
    /// One weight per feature, in [`FEATURE_NAMES`] order.
    pub weights: [f32; FEATURE_COUNT],
}

impl<'a> Spec<'a> {
    /// Estimated token count for raw UTF-8 bytes.
    ///
    /// # Panics
    ///
    /// If `bytes` is longer than `i32::MAX` bytes.
    pub fn estimate_bytes(&self, bytes: &[u8]) -> usize {
        assert!(
            i32::try_from(bytes.len()).is_ok(),
            "text is longer than the estimator accepts"
        );
        if bytes.is_empty() {
            return 0;
        }
        round(self.raw(bytes))
    }

    /// The unrounded model output. Zero for empty input, which has no intercept.
    pub fn raw(&self, s: &[u8]) -> f64 {
        self.predict(&features(s))
    }

    fn predict(&self, features: &[f32; FEATURE_COUNT]) -> f64 {
        f64::from(dot(features, &self.weights))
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
    } else if e < 1.0 {
        1
    } else {
        (e + 0.5) as i32 as usize
    }
}

/// x[0]*w[0] + x[1]*w[1] + ... in f32, summed left to right.
#[inline]
fn dot(x: &[f32], w: &[f32]) -> f32 {
    let mut terms = x.iter().zip(w).map(|(a, b)| a * b);
    let first = terms.next().unwrap_or(0.0);
    terms.fold(first, |acc, t| acc + t)
}

/// A model of total input tokens for a single nonempty user text message. The intercept
/// includes the provider's message framing.
#[derive(Debug)]
pub struct SingleUserEstimator<'a> {
    /// The provider model ID.
    pub id: TokenizerId<'a>,
    /// The segmentation algorithm its registry entry declares.
    pub family: litetok_registry::TokenizerFamily,
    /// One weight per feature, in [`FEATURE_NAMES`] order.
    pub weights: [f32; FEATURE_COUNT],
}

impl SingleUserEstimator<'_> {
    #[doc(hidden)]
    pub fn raw(&self, text: &str) -> f64 {
        self.raw_bytes(text.as_bytes())
    }

    fn raw_bytes(&self, bytes: &[u8]) -> f64 {
        assert!(
            i32::try_from(bytes.len()).is_ok(),
            "text is longer than the estimator accepts"
        );
        f64::from(dot(&features(bytes), &self.weights))
    }

    /// Estimated input tokens for one user message with default settings and no system prompt,
    /// tools or attachments. `None` for empty text, which is outside the calibrated request shape.
    pub fn estimate(&self, text: &str) -> Option<usize> {
        self.estimate_bytes(text.as_bytes())
    }

    /// [`estimate`](Self::estimate) for raw UTF-8 bytes. Invalid sequences are counted byte by byte.
    pub fn estimate_bytes(&self, bytes: &[u8]) -> Option<usize> {
        if bytes.is_empty() {
            return None;
        }
        Some(round(self.raw_bytes(bytes)))
    }
}
