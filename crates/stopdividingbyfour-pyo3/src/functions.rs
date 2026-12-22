use pyo3::prelude::*;
use stopdividingbyfour_runtime::binding;

#[cfg(any(feature = "estimate", feature = "sniff"))]
use crate::error::Result;
#[cfg(feature = "sniff")]
use crate::media::ImageDimensions;

/// Estimated input tokens of one nonempty user message for a provider model in `request_models()`.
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

/// Names of every compiled-in text tokenizer, sorted.
#[pyfunction]
pub fn tokenizers() -> Vec<&'static str> {
    binding::tokenizers()
}

/// Names of every compiled-in image spec, sorted.
#[pyfunction]
pub fn image_specs() -> Vec<&'static str> {
    binding::image_specs()
}

/// Names of every compiled-in audio spec, sorted.
#[pyfunction]
pub fn audio_specs() -> Vec<&'static str> {
    binding::audio_specs()
}

/// Sniffs dimensions and format from PNG, JPEG, WebP, or GIF header bytes.
#[cfg(feature = "sniff")]
#[pyfunction]
pub fn image_dimensions(data: &[u8]) -> Result<ImageDimensions> {
    let dims = binding::image_dimensions(data)?;
    Ok(ImageDimensions {
        width: dims.width.get(),
        height: dims.height.get(),
        format: dims.format.as_str(),
    })
}
