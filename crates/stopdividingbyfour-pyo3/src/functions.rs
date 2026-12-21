use pyo3::prelude::*;
use stopdividingbyfour_runtime::binding;

#[cfg(feature = "estimate")]
use crate::error::Result;

/// Estimated input tokens of one nonempty user message for a calibrated provider model.
#[cfg(feature = "estimate")]
#[pyfunction]
pub fn estimate_single_user(model: &str, text: &str) -> Result<usize> {
    Ok(binding::estimate_single_user(model, text)?)
}

/// Provider model IDs with single-user-message estimates.
#[cfg(feature = "estimate")]
#[pyfunction]
pub fn request_models() -> Vec<&'static str> {
    binding::request_models()
}

/// Names of every compiled-in tokenizer, sorted.
#[pyfunction]
pub fn tokenizers() -> Vec<&'static str> {
    binding::tokenizers()
}
