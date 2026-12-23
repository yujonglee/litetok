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
    /// Width in pixels.
    #[pyo3(get)]
    pub width: u32,
    /// Height in pixels.
    #[pyo3(get)]
    pub height: u32,
    /// "png", "jpeg", "webp" or "gif".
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
    /// Tokens for text.
    #[pyo3(get)]
    pub text: usize,
    /// Tokens for images.
    #[pyo3(get)]
    pub image: usize,
    /// Tokens for audio.
    #[pyo3(get)]
    pub audio: usize,
    /// Video tokens, including any selected soundtrack.
    #[pyo3(get)]
    pub video: usize,
    /// Tokens the provider adds around the content.
    #[pyo3(get)]
    pub overhead: usize,
}

impl From<stopdividingbyfour_runtime::TokenBreakdown> for TokenBreakdown {
    fn from(b: stopdividingbyfour_runtime::TokenBreakdown) -> Self {
        Self {
            text: b.text,
            image: b.image,
            audio: b.audio,
            video: b.video,
            overhead: b.overhead,
        }
    }
}

#[pymethods]
impl TokenBreakdown {
    /// Total tokens across all modalities plus overhead.
    #[getter]
    fn total(&self) -> usize {
        self.text
            .saturating_add(self.image)
            .saturating_add(self.audio)
            .saturating_add(self.video)
            .saturating_add(self.overhead)
    }

    fn __repr__(&self) -> String {
        format!(
            "TokenBreakdown(text={}, image={}, audio={}, video={}, overhead={}, total={})",
            self.text,
            self.image,
            self.audio,
            self.video,
            self.overhead,
            self.total()
        )
    }
}

macro_rules! media_counter {
    ($counter:ident, $kind:literal, $article:literal, $repr:ident, { $($method:item)* }) => {
        #[doc = concat!("A supported ", $kind, " token counter, looked up by spec name or model ID.")]
        #[pyclass(frozen, eq, hash, from_py_object)]
        #[derive(Clone, Copy, PartialEq, Eq, Hash)]
        pub struct $counter {
            inner: stopdividingbyfour_runtime::$counter,
        }

        impl $counter {
            pub fn inner(&self) -> stopdividingbyfour_runtime::$counter {
                self.inner
            }
        }

        impl From<stopdividingbyfour_runtime::$counter> for $counter {
            fn from(inner: stopdividingbyfour_runtime::$counter) -> Self {
                Self { inner }
            }
        }

        #[pymethods]
        impl $counter {
            #[doc = concat!("Looks up ", $article, " ", $kind, " counter by its spec name.")]
            #[new]
            fn new(name: &str) -> Result<Self> {
                Ok(stopdividingbyfour_runtime::$counter::from_name(name)?.into())
            }

            #[doc = concat!("Looks up ", $article, " ", $kind, " counter by its spec name. Same as ", stringify!($counter), "(name).")]
            #[staticmethod]
            fn from_name(name: &str) -> Result<Self> {
                Self::new(name)
            }

            #[doc = concat!("Looks up ", $article, " ", $kind, " counter by provider model ID.")]
            #[staticmethod]
            fn from_model(model: &str) -> Result<Self> {
                Ok(stopdividingbyfour_runtime::$counter::from_model(model)?.into())
            }

            /// The spec name.
            #[getter]
            fn name(&self) -> &'static str {
                self.inner.name()
            }

            $($method)*

            fn __repr__(&self) -> String {
                binding::$repr(self.inner)
            }
        }
    };
}

media_counter!(ImageCounter, "image", "an", image_repr, {
    /// Tokens for an image of this size in pixels. `detail` is "auto", "low" or "high".
    #[pyo3(signature = (width, height, detail = "auto"))]
    fn count(&self, width: u32, height: u32, detail: &str) -> Result<usize> {
        let detail = parse_detail(detail)?;
        Ok(binding::count_image(self.inner, width, height, detail)?)
    }

    /// Tokens for PNG, JPEG, WebP, or GIF data, with the size read from its header. `detail` is "auto", "low" or "high".
    #[cfg(feature = "sniff")]
    #[pyo3(signature = (data, detail = "auto"))]
    fn count_bytes(&self, data: &[u8], detail: &str) -> Result<usize> {
        let detail = parse_detail(detail)?;
        Ok(self.inner.count_bytes(data, detail)?)
    }
});

media_counter!(AudioCounter, "audio", "an", audio_repr, {
    /// Tokens for `duration_ms` milliseconds of audio.
    fn count(&self, duration_ms: u64) -> usize {
        binding::count_audio(self.inner, duration_ms)
    }
});

media_counter!(VideoCounter, "video", "a", video_repr, {
    /// Estimate a clip using the model sampling defaults or supplied frame metadata.
    #[pyo3(signature = (duration_ms, resolution = "default", fps = None, include_audio = true, *, width = None, height = None, source_frames = None, sampled_frames = None))]
    #[allow(clippy::too_many_arguments)]
    fn count(
        &self,
        duration_ms: u64,
        resolution: &str,
        fps: Option<f64>,
        include_audio: bool,
        width: Option<u32>,
        height: Option<u32>,
        source_frames: Option<u32>,
        sampled_frames: Option<u32>,
    ) -> Result<usize> {
        let input = binding::video_input(duration_ms, resolution, fps, include_audio)?;
        let input = binding::video_metadata(input, width, height, source_frames, sampled_frames)?;
        Ok(self.inner.count(input)?)
    }
});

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
    /// Looks up a model by provider model ID.
    #[new]
    fn new(id: &str) -> Result<Self> {
        Ok(Self {
            inner: stopdividingbyfour_runtime::Model::from_id(id)?,
        })
    }

    /// Looks up a model by provider model ID. Same as Model(id).
    #[staticmethod]
    fn from_id(id: &str) -> Result<Self> {
        Self::new(id)
    }

    /// The model ID.
    #[getter]
    fn id(&self) -> &str {
        self.inner.id()
    }

    /// The text tokenizer, or `None` when the model has none.
    #[getter]
    fn text(&self) -> Option<TextTokenizer> {
        self.inner.text().map(TextTokenizer::from)
    }

    /// The image counter, or `None` when the model has none.
    #[getter]
    fn image(&self) -> Option<ImageCounter> {
        self.inner.image().map(ImageCounter::from)
    }

    /// The audio counter, or `None` when the model has none.
    #[getter]
    fn audio(&self) -> Option<AudioCounter> {
        self.inner.audio().map(AudioCounter::from)
    }

    /// The video counter, or `None` when the model has none.
    #[getter]
    fn video(&self) -> Option<VideoCounter> {
        self.inner.video().map(VideoCounter::from)
    }

    /// Tokens for an image of this size in pixels. `detail` is "auto", "low" or "high".
    #[pyo3(signature = (width, height, detail = "auto"))]
    fn count_image(&self, width: u32, height: u32, detail: &str) -> Result<usize> {
        let detail = parse_detail(detail)?;
        let input = ImageInput::new(width, height)
            .map_err(stopdividingbyfour_runtime::Error::from)?
            .with_detail(detail);
        Ok(self.inner.count_image(input)?)
    }

    /// Tokens for PNG, JPEG, WebP, or GIF data, with the size read from its header. `detail` is "auto", "low" or "high".
    #[cfg(feature = "sniff")]
    #[pyo3(signature = (data, detail = "auto"))]
    fn count_image_bytes(&self, data: &[u8], detail: &str) -> Result<usize> {
        let detail = parse_detail(detail)?;
        Ok(self.inner.count_image_bytes(data, detail)?)
    }

    /// Estimate a clip using the model sampling defaults or supplied frame metadata.
    #[pyo3(signature = (duration_ms, resolution = "default", fps = None, include_audio = true, *, width = None, height = None, source_frames = None, sampled_frames = None))]
    #[allow(clippy::too_many_arguments)]
    fn count_video(
        &self,
        duration_ms: u64,
        resolution: &str,
        fps: Option<f64>,
        include_audio: bool,
        width: Option<u32>,
        height: Option<u32>,
        source_frames: Option<u32>,
        sampled_frames: Option<u32>,
    ) -> Result<usize> {
        let input = binding::video_input(duration_ms, resolution, fps, include_audio)?;
        let input = binding::video_metadata(input, width, height, source_frames, sampled_frames)?;
        Ok(self.inner.count_video(input)?)
    }

    /// Tokens for `duration_ms` milliseconds of audio.
    fn count_audio(&self, duration_ms: u64) -> Result<usize> {
        Ok(self.inner.count_audio(AudioInput::from_ms(duration_ms))?)
    }

    fn __repr__(&self) -> String {
        format!("Model({:?})", self.inner.id())
    }
}
