use pyo3::prelude::*;
use stopdividingbyfour_runtime::{binding, AudioInput, ImageDetail, ImageInput};

use crate::error::Result;
use crate::tokenizer::TextTokenizer;

fn parse_detail(detail: &str) -> Result<ImageDetail> {
    Ok(binding::parse_image_detail(detail)?)
}

/// Dimensions and format sniffed from an image header.
#[cfg(feature = "sniff")]
#[pyclass(frozen, eq, hash, from_py_object)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ImageDimensions {
    #[pyo3(get)]
    pub width: u32,
    #[pyo3(get)]
    pub height: u32,
    #[pyo3(get)]
    pub format: &'static str,
}

#[cfg(feature = "sniff")]
#[pymethods]
impl ImageDimensions {
    fn __repr__(&self) -> String {
        format!(
            "ImageDimensions(width={}, height={}, format={:?})",
            self.width, self.height, self.format
        )
    }
}

/// Per-modality token count breakdown.
#[pyclass(frozen, eq, hash, from_py_object)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct TokenBreakdown {
    #[pyo3(get)]
    pub text: usize,
    #[pyo3(get)]
    pub image: usize,
    #[pyo3(get)]
    pub audio: usize,
    #[pyo3(get)]
    pub overhead: usize,
}

impl From<stopdividingbyfour_runtime::TokenBreakdown> for TokenBreakdown {
    fn from(b: stopdividingbyfour_runtime::TokenBreakdown) -> Self {
        Self {
            text: b.text,
            image: b.image,
            audio: b.audio,
            overhead: b.overhead,
        }
    }
}

#[pymethods]
impl TokenBreakdown {
    /// Total tokens across all modalities plus overhead.
    #[getter]
    fn total(&self) -> usize {
        self.text + self.image + self.audio + self.overhead
    }

    fn __repr__(&self) -> String {
        format!(
            "TokenBreakdown(text={}, image={}, audio={}, overhead={}, total={})",
            self.text,
            self.image,
            self.audio,
            self.overhead,
            self.total()
        )
    }
}

/// A supported image token counter, looked up by spec name or model ID.
#[pyclass(frozen, eq, hash, from_py_object)]
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct ImageCounter {
    inner: stopdividingbyfour_runtime::ImageCounter,
}

impl ImageCounter {
    pub fn inner(&self) -> stopdividingbyfour_runtime::ImageCounter {
        self.inner
    }
}

impl From<stopdividingbyfour_runtime::ImageCounter> for ImageCounter {
    fn from(inner: stopdividingbyfour_runtime::ImageCounter) -> Self {
        Self { inner }
    }
}

#[pymethods]
impl ImageCounter {
    #[new]
    fn new(name: &str) -> Result<Self> {
        Ok(stopdividingbyfour_runtime::ImageCounter::from_name(name)?.into())
    }

    #[staticmethod]
    fn from_name(name: &str) -> Result<Self> {
        Self::new(name)
    }

    #[staticmethod]
    fn from_model(model: &str) -> Result<Self> {
        Ok(stopdividingbyfour_runtime::ImageCounter::from_model(model)?.into())
    }

    #[getter]
    fn name(&self) -> &'static str {
        self.inner.name()
    }

    #[pyo3(signature = (width, height, detail = "auto"))]
    fn count(&self, width: u32, height: u32, detail: &str) -> Result<usize> {
        let detail = parse_detail(detail)?;
        Ok(binding::count_image(self.inner, width, height, detail)?)
    }

    #[cfg(feature = "sniff")]
    #[pyo3(signature = (data, detail = "auto"))]
    fn count_bytes(&self, data: &[u8], detail: &str) -> Result<usize> {
        let detail = parse_detail(detail)?;
        Ok(self.inner.count_bytes(data, detail)?)
    }

    fn __repr__(&self) -> String {
        format!("ImageCounter({:?})", self.inner.name())
    }
}

/// A supported audio token counter, looked up by spec name or model ID.
#[pyclass(frozen, eq, hash, from_py_object)]
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct AudioCounter {
    inner: stopdividingbyfour_runtime::AudioCounter,
}

impl AudioCounter {
    pub fn inner(&self) -> stopdividingbyfour_runtime::AudioCounter {
        self.inner
    }
}

impl From<stopdividingbyfour_runtime::AudioCounter> for AudioCounter {
    fn from(inner: stopdividingbyfour_runtime::AudioCounter) -> Self {
        Self { inner }
    }
}

#[pymethods]
impl AudioCounter {
    #[new]
    fn new(name: &str) -> Result<Self> {
        Ok(stopdividingbyfour_runtime::AudioCounter::from_name(name)?.into())
    }

    #[staticmethod]
    fn from_name(name: &str) -> Result<Self> {
        Self::new(name)
    }

    #[staticmethod]
    fn from_model(model: &str) -> Result<Self> {
        Ok(stopdividingbyfour_runtime::AudioCounter::from_model(model)?.into())
    }

    #[getter]
    fn name(&self) -> &'static str {
        self.inner.name()
    }

    fn count(&self, duration_ms: u64) -> usize {
        binding::count_audio(self.inner, duration_ms)
    }

    fn __repr__(&self) -> String {
        format!("AudioCounter({:?})", self.inner.name())
    }
}

/// A resolved multimodal model handle.
#[pyclass(frozen)]
pub struct Model {
    inner: stopdividingbyfour_runtime::Model,
}

impl Model {
    pub fn inner(&self) -> &stopdividingbyfour_runtime::Model {
        &self.inner
    }
}

#[pymethods]
impl Model {
    #[new]
    fn new(id: &str) -> Result<Self> {
        Ok(Self {
            inner: stopdividingbyfour_runtime::Model::from_id(id)?,
        })
    }

    #[staticmethod]
    fn from_id(id: &str) -> Result<Self> {
        Self::new(id)
    }

    #[getter]
    fn id(&self) -> &str {
        self.inner.id()
    }

    #[getter]
    fn text(&self) -> Option<TextTokenizer> {
        self.inner.text().map(TextTokenizer::from)
    }

    #[getter]
    fn image(&self) -> Option<ImageCounter> {
        self.inner.image().map(ImageCounter::from)
    }

    #[getter]
    fn audio(&self) -> Option<AudioCounter> {
        self.inner.audio().map(AudioCounter::from)
    }

    #[pyo3(signature = (width, height, detail = "auto"))]
    fn count_image(&self, width: u32, height: u32, detail: &str) -> Result<usize> {
        let detail = parse_detail(detail)?;
        let input = ImageInput::new(width, height)
            .map_err(stopdividingbyfour_runtime::Error::from)?
            .with_detail(detail);
        Ok(self.inner.count_image(input)?)
    }

    #[cfg(feature = "sniff")]
    #[pyo3(signature = (data, detail = "auto"))]
    fn count_image_bytes(&self, data: &[u8], detail: &str) -> Result<usize> {
        let detail = parse_detail(detail)?;
        Ok(self.inner.count_image_bytes(data, detail)?)
    }

    fn count_audio(&self, duration_ms: u64) -> Result<usize> {
        Ok(self.inner.count_audio(AudioInput::from_ms(duration_ms))?)
    }

    fn __repr__(&self) -> String {
        format!("Model({:?})", self.inner.id())
    }
}
