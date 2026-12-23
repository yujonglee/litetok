//! Text scanning helpers shared by the feature extractors.

pub(crate) mod pairs;
#[cfg(any(
    test,
    target_feature = "neon",
    target_feature = "sse2",
    target_feature = "simd128"
))]
pub(crate) mod runs;
mod script;
mod utf8;

pub(crate) use script::{script, Script};
pub(crate) use utf8::{decode_3byte, decode_non_ascii};
