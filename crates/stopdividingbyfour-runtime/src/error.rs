use alloc::{string::String, vec::Vec};

use stopdividingbyfour_core::MediaError;
#[cfg(feature = "sniff")]
use stopdividingbyfour_core::SniffError;
use stopdividingbyfour_registry::Modality;

use crate::{AudioCounter, ImageCounter, TextTokenizer, VideoCounter};

/// A result that fails with [`Error`].
pub type Result<T, E = Error> = core::result::Result<T, E>;

/// Why a model, tokenizer, or media operation failed.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum Error {
    /// A text estimate failed, including when a request exceeds the byte limit.
    #[cfg(feature = "estimate")]
    #[error(transparent)]
    Estimate(#[from] crate::EstimateError),
    /// Invalid or missing metadata for the selected video rule.
    #[error("{0}")]
    InvalidVideo(&'static str),
    /// Returned by [`TextTokenizer::from_name`] for a name that is not in the registry.
    #[error("unknown tokenizer {name:?}; supported: {}", supported_text(|_| true))]
    UnknownTokenizer {
        /// The name that was asked for.
        name: String,
    },
    /// Returned by [`ImageCounter::from_name`] for an image spec name that is not in the registry.
    #[error("unknown image spec {name:?}; supported: {}", supported_images())]
    UnknownImageSpec {
        /// The spec name that was asked for.
        name: String,
    },
    /// Returned by [`AudioCounter::from_name`] for an audio spec name that is not in the registry.
    #[error("unknown audio spec {name:?}; supported: {}", supported_audio())]
    UnknownAudioSpec {
        /// The spec name that was asked for.
        name: String,
    },
    /// Returned by [`VideoCounter::from_name`] for a video spec name that is not in the registry.
    #[error("unknown video spec {name:?}; supported: {}", supported_video())]
    UnknownVideoSpec {
        /// The spec name that was asked for.
        name: String,
    },
    /// Returned for a model ID that is not in the catalog.
    #[error("unknown model {name:?}")]
    UnknownModel {
        /// The model ID that was asked for.
        name: String,
    },
    /// Returned by [`TextTokenizer::from_model`] when a model's text tokenizer is not compiled
    /// into this build.
    #[error("model {model:?} uses tokenizer {tokenizer:?}, which this build does not include")]
    UnsupportedTokenizer {
        /// The model ID that was asked for.
        model: String,
        /// The tokenizer ID the model resolved to.
        tokenizer: String,
    },
    /// The registry explicitly excludes estimation for this model.
    #[cfg(feature = "snapshot")]
    #[error("estimation is disabled for model {model:?}")]
    EstimationDisabled { model: String },
    /// Returned when a model does not support the requested input modality.
    #[error("model {model:?} does not support {modality} token counting")]
    UnsupportedModality {
        /// The model ID that was asked for.
        model: String,
        /// The unsupported modality.
        modality: Modality,
    },
    /// Returned when an image has zero width or height.
    #[error("image dimensions must be positive, got {width}x{height}")]
    InvalidDimensions {
        /// Width in pixels.
        width: u32,
        /// Height in pixels.
        height: u32,
    },
    /// Returned by [`TextTokenizer::encode`] and [`TextTokenizer::count_exact`] for a tokenizer
    /// without a bundled vocabulary.
    #[cfg(feature = "exact")]
    #[error(
        "tokenizer {name:?} has no exact encoder; supported: {}",
        supported_text(TextTokenizer::supports_exact)
    )]
    ExactUnavailable {
        /// The tokenizer's name.
        name: &'static str,
    },
    /// Returned when image header sniffing fails.
    #[cfg(feature = "sniff")]
    #[error(transparent)]
    Sniff(#[from] SniffError),
}

impl From<MediaError> for Error {
    #[inline]
    fn from(err: MediaError) -> Self {
        match err {
            MediaError::InvalidVideo(reason) => Self::InvalidVideo(reason),
            MediaError::InvalidDimensions { width, height } => {
                Self::InvalidDimensions { width, height }
            }
        }
    }
}

impl Error {
    /// The tokenizer, spec, or model name that was asked for, if applicable.
    pub fn name(&self) -> &str {
        match self {
            #[cfg(feature = "estimate")]
            Self::Estimate(_) => "",
            Self::UnknownTokenizer { name }
            | Self::UnknownImageSpec { name }
            | Self::UnknownAudioSpec { name }
            | Self::UnknownVideoSpec { name }
            | Self::UnknownModel { name } => name,
            Self::UnsupportedTokenizer { model, .. } | Self::UnsupportedModality { model, .. } => {
                model
            }
            #[cfg(feature = "snapshot")]
            Self::EstimationDisabled { model } => model,
            Self::InvalidDimensions { .. } | Self::InvalidVideo(_) => "",
            #[cfg(feature = "exact")]
            Self::ExactUnavailable { name } => name,
            #[cfg(feature = "sniff")]
            Self::Sniff(_) => "",
        }
    }
}

fn supported_text(keep: fn(TextTokenizer) -> bool) -> String {
    TextTokenizer::all()
        .filter(|&t| keep(t))
        .map(TextTokenizer::name)
        .collect::<Vec<_>>()
        .join(", ")
}

fn supported_images() -> String {
    ImageCounter::all()
        .map(ImageCounter::name)
        .collect::<Vec<_>>()
        .join(", ")
}

fn supported_audio() -> String {
    AudioCounter::all()
        .map(AudioCounter::name)
        .collect::<Vec<_>>()
        .join(", ")
}

fn supported_video() -> String {
    VideoCounter::all()
        .map(VideoCounter::name)
        .collect::<Vec<_>>()
        .join(", ")
}
