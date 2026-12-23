use pyo3::prelude::*;
use stopdividingbyfour_runtime::binding;

#[cfg(any(feature = "estimate", feature = "sniff"))]
use crate::error::Result;
#[cfg(feature = "sniff")]
use crate::media::ImageDimensions;

/// Estimated raw-text count, estimator ID and optional fallback reason.
#[cfg(feature = "estimate")]
#[pyclass(frozen, eq, hash, from_py_object, get_all)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct TextEstimate {
    /// Estimated raw-text tokens, excluding message framing.
    pub count: usize,
    /// ID of the estimator that produced the count.
    pub estimator: &'static str,
    /// Why substitute weights were used, or None for assigned weights.
    pub fallback: Option<&'static str>,
}

#[cfg(feature = "estimate")]
#[pymethods]
impl TextEstimate {
    fn __repr__(&self) -> String {
        let fallback = match self.fallback {
            Some(reason) => format!("{reason:?}"),
            None => "None".to_owned(),
        };
        format!(
            "TextEstimate(count={}, estimator={:?}, fallback={fallback})",
            self.count, self.estimator
        )
    }
}

/// Estimate raw text using the model's assigned weights or a local substitute.
#[cfg(feature = "estimate")]
#[pyfunction]
pub fn estimate_text(model: &str, text: &str) -> Result<TextEstimate> {
    let result = stopdividingbyfour_runtime::estimate_text(model, text)?;
    Ok(TextEstimate {
        count: result.count,
        estimator: result.estimator,
        fallback: result.fallback.map(|reason| reason.as_str()),
    })
}

/// Provider model IDs with their own request estimator. A custom model can use one as its base.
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

/// Names of every compiled-in video spec, sorted.
#[pyfunction]
pub fn video_specs() -> Vec<&'static str> {
    binding::video_specs()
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
