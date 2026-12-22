//! Resolved image, audio and video token counters.

use alloc::string::ToString;
use core::fmt;
use core::str::FromStr;

#[cfg(feature = "sniff")]
use stopdividingbyfour_core::image_dimensions;
use stopdividingbyfour_core::{
    AudioInput, AudioSpec, ImageDetail, ImageInput, ImageSpec, VideoInput, VideoSpec,
};
use stopdividingbyfour_registry::{
    Audio, AudioFormula, AudioSpecId, Image, ImageFormula, ImageSpecId, Modality, ModelId,
    ModelResolver, Video, VideoFormula, VideoSpecId,
};

use crate::{model, BundledCatalog, Error, Result};

/// A supported image token counter. Cheap to copy.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct ImageCounter {
    spec: &'static ImageSpec<'static>,
}

impl ImageCounter {
    /// Looks up an image counter by its registry spec name, such as `"openai-tile-85-170"`.
    #[inline]
    pub fn from_name(name: &str) -> Result<Self> {
        Self::index_of(name)
            .map(|i| Self {
                spec: &model::IMAGE_SPECS[i],
            })
            .ok_or_else(|| Error::UnknownImageSpec {
                name: name.to_string(),
            })
    }

    /// Looks up an image counter by its spec ID.
    #[inline]
    pub fn from_id(id: ImageSpecId<'_>) -> Result<Self> {
        Self::from_name(id.as_str())
    }

    /// Looks up an image counter by provider or checkpoint model ID, such as `"gpt-4o"`.
    #[inline]
    pub fn from_model(model_id: &str) -> Result<Self> {
        Self::from_model_with(model_id, &BundledCatalog)
    }

    /// Looks up an image counter by model ID using a caller-supplied [`ModelResolver<Image>`].
    #[inline]
    pub fn from_model_with(model_id: &str, resolver: &impl ModelResolver<Image>) -> Result<Self> {
        let id = ModelId::new(model_id)
            .and_then(|id| resolver.resolve(id))
            .ok_or_else(|| Error::UnsupportedModality {
                model: model_id.to_string(),
                modality: Modality::Image,
            })?;
        Self::from_id(id)
    }

    /// Returns the image counter at `index` in [`ImageCounter::all`], or `None` if out of bounds.
    #[inline]
    pub fn by_index(index: usize) -> Option<Self> {
        model::IMAGE_SPECS.get(index).map(|spec| Self { spec })
    }

    /// Returns the index of the spec named `name` in [`ImageCounter::all`], or `None` if unknown.
    #[inline]
    pub fn index_of(name: &str) -> Option<usize> {
        model::IMAGE_SPECS
            .binary_search_by(|spec| spec.id.as_str().cmp(name))
            .ok()
    }

    /// Every compiled-in image counter, sorted by spec name.
    #[inline]
    pub fn all() -> impl ExactSizeIterator<Item = Self> {
        model::IMAGE_SPECS.iter().map(|spec| Self { spec })
    }

    /// The spec ID.
    #[inline]
    pub fn id(self) -> ImageSpecId<'static> {
        self.spec.id
    }

    /// The spec name, such as `"openai-tile-85-170"`.
    #[inline]
    pub fn name(self) -> &'static str {
        self.spec.id.as_str()
    }

    /// The analytical formula used by this counter.
    #[inline]
    pub fn formula(self) -> ImageFormula {
        self.spec.formula
    }

    /// Counts tokens for an [`ImageInput`].
    #[inline]
    pub fn count(self, input: ImageInput) -> usize {
        self.spec.count(input)
    }

    /// Counts tokens for `(width, height, detail)`.
    #[inline]
    pub fn count_dims(self, width: u32, height: u32, detail: ImageDetail) -> Result<usize> {
        Ok(self.count(ImageInput::new(width, height)?.with_detail(detail)))
    }

    /// Sniffs dimensions from PNG/JPEG/WebP/GIF header bytes and counts tokens.
    #[cfg(feature = "sniff")]
    #[inline]
    pub fn count_bytes(self, bytes: &[u8], detail: ImageDetail) -> Result<usize> {
        let dims = image_dimensions(bytes)?;
        Ok(self.count(dims.into_input().with_detail(detail)))
    }
}

impl fmt::Debug for ImageCounter {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("ImageCounter").field(&self.name()).finish()
    }
}

impl fmt::Display for ImageCounter {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name())
    }
}

impl FromStr for ImageCounter {
    type Err = Error;

    fn from_str(name: &str) -> Result<Self> {
        Self::from_name(name)
    }
}

/// A supported audio token counter. Cheap to copy.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct AudioCounter {
    spec: &'static AudioSpec<'static>,
}

impl AudioCounter {
    /// Looks up an audio counter by its registry spec name, such as `"gemini-audio-32tps"`.
    #[inline]
    pub fn from_name(name: &str) -> Result<Self> {
        Self::index_of(name)
            .map(|i| Self {
                spec: &model::AUDIO_SPECS[i],
            })
            .ok_or_else(|| Error::UnknownAudioSpec {
                name: name.to_string(),
            })
    }

    /// Looks up an audio counter by its spec ID.
    #[inline]
    pub fn from_id(id: AudioSpecId<'_>) -> Result<Self> {
        Self::from_name(id.as_str())
    }

    /// Looks up an audio counter by provider or checkpoint model ID, such as `"gemini-2.5-flash"`.
    #[inline]
    pub fn from_model(model_id: &str) -> Result<Self> {
        Self::from_model_with(model_id, &BundledCatalog)
    }

    /// Looks up an audio counter by model ID using a caller-supplied [`ModelResolver<Audio>`].
    #[inline]
    pub fn from_model_with(model_id: &str, resolver: &impl ModelResolver<Audio>) -> Result<Self> {
        let id = ModelId::new(model_id)
            .and_then(|id| resolver.resolve(id))
            .ok_or_else(|| Error::UnsupportedModality {
                model: model_id.to_string(),
                modality: Modality::Audio,
            })?;
        Self::from_id(id)
    }

    /// Returns the audio counter at `index` in [`AudioCounter::all`], or `None` if out of bounds.
    #[inline]
    pub fn by_index(index: usize) -> Option<Self> {
        model::AUDIO_SPECS.get(index).map(|spec| Self { spec })
    }

    /// Returns the index of the spec named `name` in [`AudioCounter::all`], or `None` if unknown.
    #[inline]
    pub fn index_of(name: &str) -> Option<usize> {
        model::AUDIO_SPECS
            .binary_search_by(|spec| spec.id.as_str().cmp(name))
            .ok()
    }

    /// Every compiled-in audio counter, sorted by spec name.
    #[inline]
    pub fn all() -> impl ExactSizeIterator<Item = Self> {
        model::AUDIO_SPECS.iter().map(|spec| Self { spec })
    }

    /// The spec ID.
    #[inline]
    pub fn id(self) -> AudioSpecId<'static> {
        self.spec.id
    }

    /// The spec name, such as `"gemini-audio-32tps"`.
    #[inline]
    pub fn name(self) -> &'static str {
        self.spec.id.as_str()
    }

    /// The analytical formula used by this counter.
    #[inline]
    pub fn formula(self) -> AudioFormula {
        self.spec.formula
    }

    /// Counts tokens for an [`AudioInput`].
    #[inline]
    pub fn count(self, input: AudioInput) -> usize {
        self.spec.count(input)
    }

    /// Counts tokens for a duration in milliseconds.
    #[inline]
    pub fn count_ms(self, duration_ms: u64) -> usize {
        self.count(AudioInput::from_ms(duration_ms))
    }
}

impl fmt::Debug for AudioCounter {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("AudioCounter").field(&self.name()).finish()
    }
}

impl fmt::Display for AudioCounter {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name())
    }
}

impl FromStr for AudioCounter {
    type Err = Error;

    fn from_str(name: &str) -> Result<Self> {
        Self::from_name(name)
    }
}

/// A supported video token counter. Cheap to copy.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct VideoCounter {
    spec: &'static VideoSpec<'static>,
}

impl VideoCounter {
    /// Looks up a video counter by its registry spec name, such as `"gemini-video-2"`.
    #[inline]
    pub fn from_name(name: &str) -> Result<Self> {
        Self::index_of(name)
            .map(|i| Self {
                spec: &model::VIDEO_SPECS[i],
            })
            .ok_or_else(|| Error::UnknownVideoSpec {
                name: name.to_string(),
            })
    }

    /// Looks up a video counter by its spec ID.
    #[inline]
    pub fn from_id(id: VideoSpecId<'_>) -> Result<Self> {
        Self::from_name(id.as_str())
    }

    /// Looks up a video counter by provider or checkpoint model ID, such as `"gemini-2.5-flash"`.
    #[inline]
    pub fn from_model(model_id: &str) -> Result<Self> {
        Self::from_model_with(model_id, &BundledCatalog)
    }

    /// Looks up a video counter by model ID using a caller-supplied [`ModelResolver<Video>`].
    #[inline]
    pub fn from_model_with(model_id: &str, resolver: &impl ModelResolver<Video>) -> Result<Self> {
        let id = ModelId::new(model_id)
            .and_then(|id| resolver.resolve(id))
            .ok_or_else(|| Error::UnsupportedModality {
                model: model_id.to_string(),
                modality: Modality::Video,
            })?;
        Self::from_id(id)
    }

    /// Returns the video counter at `index` in [`VideoCounter::all`], or `None` if out of bounds.
    #[inline]
    pub fn by_index(index: usize) -> Option<Self> {
        model::VIDEO_SPECS.get(index).map(|spec| Self { spec })
    }

    /// Returns the index of the spec named `name` in [`VideoCounter::all`], or `None` if unknown.
    #[inline]
    pub fn index_of(name: &str) -> Option<usize> {
        model::VIDEO_SPECS
            .binary_search_by(|spec| spec.id.as_str().cmp(name))
            .ok()
    }

    /// Every compiled-in video counter, sorted by spec name.
    #[inline]
    pub fn all() -> impl ExactSizeIterator<Item = Self> {
        model::VIDEO_SPECS.iter().map(|spec| Self { spec })
    }

    /// The spec ID.
    #[inline]
    pub fn id(self) -> VideoSpecId<'static> {
        self.spec.id
    }

    /// The spec name, such as `"gemini-video-2"`.
    #[inline]
    pub fn name(self) -> &'static str {
        self.spec.id.as_str()
    }

    /// The analytical formula used by this counter.
    #[inline]
    pub fn formula(self) -> VideoFormula {
        self.spec.formula
    }

    /// Estimates one clip, tool read or sequence of selected frames.
    #[inline]
    pub fn count(self, input: VideoInput) -> Result<usize> {
        self.spec.count(input).map_err(Into::into)
    }

    /// Uses model defaults. Returns an error if the model requires frame metadata.
    #[inline]
    pub fn count_ms(self, duration_ms: u64) -> Result<usize> {
        self.count(VideoInput::from_ms(duration_ms))
    }
}

impl fmt::Debug for VideoCounter {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("VideoCounter").field(&self.name()).finish()
    }
}

impl fmt::Display for VideoCounter {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name())
    }
}

impl FromStr for VideoCounter {
    type Err = Error;

    fn from_str(name: &str) -> Result<Self> {
        Self::from_name(name)
    }
}
