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

macro_rules! media_counter {
    (
        $counter:ident, $kind:ident, $spec:ident, $id:ident, $formula:ident, $unknown:ident;
        tables: $specs:ident, $models:ident, $prefixes:ident;
        docs: $article:literal, $noun:literal, $spec_example:literal, $model_example:literal;
    ) => {
        #[doc = concat!("A supported ", $noun, " token counter. Cheap to copy.")]
        #[derive(Clone, Copy, PartialEq, Eq, Hash)]
        pub struct $counter {
            spec: &'static $spec<'static>,
        }

        impl $counter {
            #[doc = concat!("Looks up ", $article, " ", $noun,
                " counter by its registry spec name, such as `", stringify!($spec_example), "`.")]
            #[inline]
            pub fn from_name(name: &str) -> Result<Self> {
                Self::index_of(name)
                    .map(|i| Self {
                        spec: &model::$specs[i],
                    })
                    .ok_or_else(|| Error::$unknown {
                        name: name.to_string(),
                    })
            }

            #[doc = concat!("Looks up ", $article, " ", $noun, " counter by its spec ID.")]
            #[inline]
            pub fn from_id(id: $id<'_>) -> Result<Self> {
                Self::from_name(id.as_str())
            }

            #[doc = concat!("Looks up ", $article, " ", $noun,
                " counter by provider or checkpoint model ID, such as `", stringify!($model_example), "`.")]
            #[inline]
            pub fn from_model(model_id: &str) -> Result<Self> {
                Self::from_model_with(model_id, &BundledCatalog)
            }

            #[doc = concat!("Looks up ", $article, " ", $noun,
                " counter by model ID using a caller-supplied [`ModelResolver<", stringify!($kind), ">`].")]
            #[inline]
            pub fn from_model_with(
                model_id: &str,
                resolver: &impl ModelResolver<$kind>,
            ) -> Result<Self> {
                let id = ModelId::new(model_id)
                    .and_then(|id| resolver.resolve(id))
                    .ok_or_else(|| Error::UnsupportedModality {
                        model: model_id.to_string(),
                        modality: Modality::$kind,
                    })?;
                Self::from_id(id)
            }

            #[doc = concat!("Returns the ", $noun, " counter at `index` in [`",
                stringify!($counter), "::all`], or `None` if out of bounds.")]
            #[inline]
            pub fn by_index(index: usize) -> Option<Self> {
                model::$specs.get(index).map(|spec| Self { spec })
            }

            #[doc = concat!("Returns the index of the spec named `name` in [`",
                stringify!($counter), "::all`], or `None` if unknown.")]
            #[inline]
            pub fn index_of(name: &str) -> Option<usize> {
                model::$specs
                    .binary_search_by(|spec| spec.id.as_str().cmp(name))
                    .ok()
            }

            #[doc = concat!("Every compiled-in ", $noun, " counter, sorted by spec name.")]
            #[inline]
            pub fn all() -> impl ExactSizeIterator<Item = Self> {
                model::$specs.iter().map(|spec| Self { spec })
            }

            /// The spec ID.
            #[inline]
            pub fn id(self) -> $id<'static> {
                self.spec.id
            }

            #[doc = concat!("The spec name, such as `", stringify!($spec_example), "`.")]
            #[inline]
            pub fn name(self) -> &'static str {
                self.spec.id.as_str()
            }

            /// The analytical formula used by this counter.
            #[inline]
            pub fn formula(self) -> $formula {
                self.spec.formula
            }
        }

        impl fmt::Debug for $counter {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.debug_tuple(stringify!($counter)).field(&self.name()).finish()
            }
        }

        impl fmt::Display for $counter {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str(self.name())
            }
        }

        impl FromStr for $counter {
            type Err = Error;

            fn from_str(name: &str) -> Result<Self> {
                Self::from_name(name)
            }
        }

        impl ModelResolver<$kind> for BundledCatalog {
            fn exact(&self, model: &str) -> Option<$id<'_>> {
                model::$models
                    .binary_search_by_key(&model, |&(name, _)| name)
                    .ok()
                    .and_then(|i| $id::new(model::$models[i].1))
            }

            fn prefixes(&self) -> impl Iterator<Item = (&str, $id<'_>)> {
                model::$prefixes
                    .iter()
                    .map(|&(prefix, id)| (prefix, $id::new(id).unwrap()))
            }
        }
    };
}

media_counter! {
    ImageCounter, Image, ImageSpec, ImageSpecId, ImageFormula, UnknownImageSpec;
    tables: IMAGE_SPECS, IMAGE_MODELS, IMAGE_PREFIXES;
    docs: "an", "image", "openai-tile-85-170", "gpt-4o";
}

impl ImageCounter {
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

media_counter! {
    AudioCounter, Audio, AudioSpec, AudioSpecId, AudioFormula, UnknownAudioSpec;
    tables: AUDIO_SPECS, AUDIO_MODELS, AUDIO_PREFIXES;
    docs: "an", "audio", "gemini-audio-32tps", "gemini-2.5-flash";
}

impl AudioCounter {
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

media_counter! {
    VideoCounter, Video, VideoSpec, VideoSpecId, VideoFormula, UnknownVideoSpec;
    tables: VIDEO_SPECS, VIDEO_MODELS, VIDEO_PREFIXES;
    docs: "a", "video", "gemini-video-2", "gemini-2.5-flash";
}

impl VideoCounter {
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
