//! The checked operations every language binding exposes, so `stopdividingbyfour-pyo3`,
//! `stopdividingbyfour-napi` and any other binding validate the same way and report the same
//! messages. A binding wraps [`Error`] in its own type to convert it into the host language's
//! exception.
//!
//! Text is UTF-8, as a string or as bytes. In bytes, invalid sequences are counted byte by byte.

use alloc::{format, string::String, vec::Vec};
use core::num::NonZeroU32;

#[cfg(feature = "sniff")]
use stopdividingbyfour_core::{
    image_dimensions as sniff_image_dimensions, ImageDimensions, SniffError,
};
use stopdividingbyfour_core::{AudioInput, ImageDetail, ImageInput, VideoInput, VideoResolution};

use crate::{AudioCounter, ImageCounter, TextTokenizer, VideoCounter};
#[cfg(feature = "estimate")]
use crate::{EstimateError, PrefixEstimate};

/// A result that fails with a binding [`Error`].
pub type Result<T, E = Error> = core::result::Result<T, E>;

/// Messages without arguments, for a binding that reports codes and cannot format an [`Error`].
pub mod messages {
    /// [`Error::TextTooLong`](super::Error::TextTooLong).
    pub const TEXT_TOO_LONG: &str = "text is longer than the estimator accepts";
    /// [`Error::EmptyMessage`](super::Error::EmptyMessage).
    pub const EMPTY_MESSAGE: &str = "expected a nonempty user message";
    /// [`Error::InvalidImageSide`](super::Error::InvalidImageSide).
    pub const INVALID_IMAGE_SIDE: &str =
        "image dimensions must be integers between 1 and 4294967295";
    pub const INVALID_VIDEO_FPS: &str = "fps must be between 0.001 and 24 in steps of 0.001";
    pub const INVALID_VIDEO_RESOLUTION: &str =
        stopdividingbyfour_core::ParseVideoResolutionError::MESSAGE;
    pub const INVALID_VIDEO_FIELD: &str = "expected a positive video dimension or frame count";
    /// [`Error::InvalidDuration`](super::Error::InvalidDuration).
    pub const INVALID_DURATION: &str =
        "durationMs must be an integer between 0 and 9007199254740991";
    pub const INVALID_AUDIO: &str = "invalid or unsupported audio data";
}

/// Every error a binding reports.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum Error {
    /// A runtime lookup, modality, dimension, sniffing, or exact-encoder error.
    #[error(transparent)]
    Runtime(#[from] crate::Error),
    /// A text longer than `i32::MAX` bytes, which the estimator cannot index.
    #[error("{}", messages::TEXT_TOO_LONG)]
    TextTooLong,
    /// No single-user-message estimator has this provider model ID.
    #[error("unknown single-user-message model {0:?}")]
    UnknownModel(String),
    /// A single-user-message estimate was asked for empty text.
    #[error("{}", messages::EMPTY_MESSAGE)]
    EmptyMessage,
    /// Bytes that are not UTF-8 were passed for exact encoding, which has no lenient reading.
    #[error("text is not valid UTF-8")]
    InvalidUtf8,
    /// Invalid image detail string or code.
    #[error("invalid image detail {0:?}; expected \"auto\", \"low\", or \"high\"")]
    InvalidImageDetail(String),
    /// A JavaScript image side that is not an integer from 1 to `u32::MAX`.
    #[error("{}", messages::INVALID_IMAGE_SIDE)]
    InvalidImageSide,
    #[error("{}", messages::INVALID_VIDEO_FPS)]
    InvalidVideoFps,
    #[error("{}", messages::INVALID_VIDEO_RESOLUTION)]
    InvalidVideoResolution,
    /// A JavaScript media duration that is not a nonnegative safe integer.
    #[error("{}", messages::INVALID_DURATION)]
    InvalidDuration,
}

/// What an [`Error`] is about, for a binding that reports codes. Unlike [`Error`], it has the same
/// variants whatever features are on, so a binding can match it exhaustively even when another
/// crate in the build turns on more of them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ErrorKind {
    /// No tokenizer has this name.
    UnknownTokenizer,
    /// The model's tokenizer is not compiled into this build.
    UnsupportedTokenizer,
    /// No image spec has this name.
    UnknownImageSpec,
    /// No audio spec has this name.
    UnknownAudioSpec,
    /// No video spec has this name.
    UnknownVideoSpec,
    /// No model has this ID.
    UnknownModel,
    /// The model does not take this kind of input.
    UnsupportedModality,
    /// An image side is zero or not an integer in range.
    InvalidDimensions,
    /// Video metadata is missing or invalid, or the options are unsupported by this model.
    InvalidVideo,
    /// A media duration is not an integer in range.
    InvalidDuration,
    /// An image detail is not a known name.
    InvalidDetail,
    /// The tokenizer has no exact encoder.
    ExactUnavailable,
    /// An image header is unrecognized or malformed.
    InvalidImage,
    /// An image header is cut off.
    TruncatedImage,
    /// The text is longer than the estimator accepts.
    TextTooLong,
    /// The user message is empty.
    EmptyMessage,
    /// The text is not valid UTF-8.
    InvalidUtf8,
}

impl Error {
    /// What the error is about.
    pub fn kind(&self) -> ErrorKind {
        match self {
            Self::Runtime(error) => match error {
                #[cfg(feature = "estimate")]
                crate::Error::Estimate(error) => Self::from(*error).kind(),
                crate::Error::UnknownTokenizer { .. } => ErrorKind::UnknownTokenizer,
                crate::Error::UnsupportedTokenizer { .. } => ErrorKind::UnsupportedTokenizer,
                crate::Error::UnknownImageSpec { .. } => ErrorKind::UnknownImageSpec,
                crate::Error::UnknownAudioSpec { .. } => ErrorKind::UnknownAudioSpec,
                crate::Error::UnknownVideoSpec { .. } => ErrorKind::UnknownVideoSpec,
                crate::Error::UnknownModel { .. } => ErrorKind::UnknownModel,
                #[cfg(feature = "snapshot")]
                crate::Error::EstimationDisabled { .. } => ErrorKind::UnsupportedModality,
                crate::Error::UnsupportedModality { .. } => ErrorKind::UnsupportedModality,
                crate::Error::InvalidDimensions { .. } => ErrorKind::InvalidDimensions,
                crate::Error::InvalidVideo(_) => ErrorKind::InvalidVideo,
                #[cfg(feature = "exact")]
                crate::Error::ExactUnavailable { .. } => ErrorKind::ExactUnavailable,
                #[cfg(feature = "sniff")]
                crate::Error::Sniff(SniffError::Truncated) => ErrorKind::TruncatedImage,
                #[cfg(feature = "sniff")]
                crate::Error::Sniff(SniffError::UnknownFormat | SniffError::InvalidHeader) => {
                    ErrorKind::InvalidImage
                }
            },
            Self::TextTooLong => ErrorKind::TextTooLong,
            Self::UnknownModel(_) => ErrorKind::UnknownModel,
            Self::EmptyMessage => ErrorKind::EmptyMessage,
            Self::InvalidUtf8 => ErrorKind::InvalidUtf8,
            Self::InvalidImageDetail(_) => ErrorKind::InvalidDetail,
            Self::InvalidImageSide => ErrorKind::InvalidDimensions,
            Self::InvalidVideoFps | Self::InvalidVideoResolution => ErrorKind::InvalidVideo,
            Self::InvalidDuration => ErrorKind::InvalidDuration,
        }
    }
}

#[cfg(feature = "estimate")]
impl From<EstimateError> for Error {
    #[inline]
    fn from(err: EstimateError) -> Self {
        match err {
            EstimateError::TextTooLong => Self::TextTooLong,
            EstimateError::EmptyMessage => Self::EmptyMessage,
        }
    }
}

/// Names of every compiled-in text tokenizer, sorted.
pub fn tokenizers() -> Vec<&'static str> {
    TextTokenizer::all().map(TextTokenizer::name).collect()
}

/// Names of every compiled-in image spec, sorted.
pub fn image_specs() -> Vec<&'static str> {
    ImageCounter::all().map(ImageCounter::name).collect()
}

/// Names of every compiled-in audio spec, sorted.
pub fn audio_specs() -> Vec<&'static str> {
    AudioCounter::all().map(AudioCounter::name).collect()
}

/// Names of every compiled-in video spec, sorted.
pub fn video_specs() -> Vec<&'static str> {
    VideoCounter::all().map(VideoCounter::name).collect()
}

/// How a binding prints a text tokenizer: `TextTokenizer("o200k_base")`.
pub fn repr(tokenizer: TextTokenizer) -> String {
    format!("{tokenizer:?}")
}

/// How a binding prints an image counter: `ImageCounter("openai-tile-85-170")`.
pub fn image_repr(counter: ImageCounter) -> String {
    format!("{counter:?}")
}

/// How a binding prints an audio counter: `AudioCounter("gemini-audio-32tps")`.
pub fn audio_repr(counter: AudioCounter) -> String {
    format!("{counter:?}")
}

/// How a binding prints a video counter: `VideoCounter("gemini-video-2")`.
pub fn video_repr(counter: VideoCounter) -> String {
    format!("{counter:?}")
}

/// Parses an image detail string (`"auto"`, `"low"`, `"high"`).
pub fn parse_image_detail(detail: &str) -> Result<ImageDetail> {
    detail
        .parse()
        .map_err(|_| Error::InvalidImageDetail(String::from(detail)))
}

/// Estimated token count for text, without special tokens.
#[cfg(feature = "estimate")]
#[inline]
pub fn count_estimate(tokenizer: TextTokenizer, text: impl AsRef<[u8]>) -> Result<usize> {
    Ok(tokenizer.try_count_estimate_bytes(text.as_ref())?)
}

/// Counts tokens for an image given dimensions and detail.
#[inline]
pub fn count_image(
    counter: ImageCounter,
    width: u32,
    height: u32,
    detail: ImageDetail,
) -> Result<usize> {
    Ok(counter.count_dims(width, height, detail)?)
}

fn positive_u32(value: f64) -> Option<NonZeroU32> {
    let n = value as u32;
    // The cast truncates, saturates and maps NaN to zero, so only an exact value survives.
    NonZeroU32::new(n).filter(|_| f64::from(n) == value)
}

/// An image input from JavaScript numbers. Each side is an integer from 1 to `u32::MAX`.
pub fn image_input_from_f64(width: f64, height: f64, detail: ImageDetail) -> Result<ImageInput> {
    Ok(ImageInput {
        width: positive_u32(width).ok_or(Error::InvalidImageSide)?,
        height: positive_u32(height).ok_or(Error::InvalidImageSide)?,
        detail,
    })
}

/// An optional JavaScript video dimension or frame count, checked before integer coercion.
pub fn video_field_from_f64(value: Option<f64>) -> Result<Option<u32>> {
    value
        .map(|v| {
            positive_u32(v)
                .map(NonZeroU32::get)
                .ok_or_else(|| crate::Error::InvalidVideo(messages::INVALID_VIDEO_FIELD).into())
        })
        .transpose()
}

/// Set optional source or processor metadata without treating zero as missing.
pub fn video_metadata(
    mut input: VideoInput,
    width: Option<u32>,
    height: Option<u32>,
    source_frames: Option<u32>,
    sampled_frames: Option<u32>,
) -> Result<VideoInput> {
    input.dimensions = match (width, height) {
        (Some(w), Some(h)) => Some((w, h)),
        (None, None) => None,
        _ => return Err(crate::Error::InvalidVideo("provide both video width and height").into()),
    };
    input.source_frames = source_frames;
    input.sampled_frames = sampled_frames;
    Ok(input)
}

/// Validates video options before applying model-specific defaults.
pub fn video_input(
    duration_ms: u64,
    resolution: &str,
    fps: Option<f64>,
    include_audio: bool,
) -> Result<VideoInput> {
    let resolution = resolution
        .parse()
        .map_err(|_| Error::InvalidVideoResolution)?;
    video_options(duration_ms, resolution, fps, include_audio)
}

fn video_options(
    duration_ms: u64,
    resolution: VideoResolution,
    fps: Option<f64>,
    include_audio: bool,
) -> Result<VideoInput> {
    let input = VideoInput::from_ms(duration_ms)
        .with_resolution(resolution)
        .with_audio(include_audio);
    match fps {
        Some(rate) => input.with_fps(rate).ok_or(Error::InvalidVideoFps),
        None => Ok(input),
    }
}

/// Decodes C and wasm video arguments. Zero omits the rate, dimensions or frame counts.
#[allow(clippy::too_many_arguments)]
pub fn video_input_from_codes(
    duration_ms: u64,
    resolution: u8,
    fps: f64,
    include_audio: bool,
    width: u32,
    height: u32,
    source_frames: u32,
    sampled_frames: u32,
) -> Result<VideoInput> {
    let resolution = VideoResolution::from_u8(resolution).ok_or(Error::InvalidVideoResolution)?;
    let input = video_options(
        duration_ms,
        resolution,
        (fps != 0.0).then_some(fps),
        include_audio,
    )?;
    let field = |n| (n != 0).then_some(n);
    video_metadata(
        input,
        field(width),
        field(height),
        field(source_frames),
        field(sampled_frames),
    )
}

/// An audio input from a JavaScript number of milliseconds, a nonnegative safe integer.
pub fn audio_input_from_f64(duration_ms: f64) -> Result<AudioInput> {
    duration_from_f64(duration_ms).map(AudioInput::from_ms)
}

/// A media duration from a JavaScript number of milliseconds.
pub fn duration_from_f64(duration_ms: f64) -> Result<u64> {
    const MAX_SAFE_INTEGER: u64 = (1 << 53) - 1;
    let ms = duration_ms as u64;
    if ms <= MAX_SAFE_INTEGER && ms as f64 == duration_ms {
        Ok(ms)
    } else {
        Err(Error::InvalidDuration)
    }
}

/// A count as every JavaScript build reports it, capped at `i32::MAX` as estimates are.
#[inline]
pub fn js_count(tokens: usize) -> i32 {
    i32::try_from(tokens).unwrap_or(i32::MAX)
}

/// Counts tokens for an audio clip given duration in milliseconds.
#[inline]
pub fn count_audio(counter: AudioCounter, duration_ms: u64) -> usize {
    counter.count(AudioInput::from_ms(duration_ms))
}

/// Sniffs image dimensions from PNG/JPEG/WebP/GIF header bytes.
#[cfg(feature = "sniff")]
#[inline]
pub fn image_dimensions(bytes: &[u8]) -> Result<ImageDimensions> {
    Ok(sniff_image_dimensions(bytes).map_err(crate::Error::from)?)
}

/// The token IDs for text passed as UTF-8 bytes.
#[cfg(feature = "exact")]
#[inline]
pub fn encode(tokenizer: TextTokenizer, text: &[u8]) -> Result<Vec<u32>> {
    let text = core::str::from_utf8(text).map_err(|_| Error::InvalidUtf8)?;
    Ok(tokenizer.encode(text)?)
}

/// Exact token count for text passed as UTF-8 bytes: the length of [`encode`].
#[cfg(feature = "exact")]
#[inline]
pub fn count_exact(tokenizer: TextTokenizer, text: &[u8]) -> Result<usize> {
    let text = core::str::from_utf8(text).map_err(|_| Error::InvalidUtf8)?;
    Ok(tokenizer.count_exact(text)?)
}

/// Appends `suffix` to an append-only estimate, keeping its total length within the estimator's limit.
#[cfg(feature = "estimate")]
#[inline]
pub fn append(prefix: &mut PrefixEstimate, suffix: impl AsRef<[u8]>) -> Result<()> {
    Ok(prefix.try_append_bytes(suffix.as_ref())?)
}

#[cfg(feature = "estimate")]
pub use crate::estimate::text_estimator_index;

/// Provider model IDs with their own request estimator. A custom model can use one as its base.
#[cfg(feature = "estimate")]
pub fn request_models() -> Vec<&'static str> {
    crate::request_models()
        .iter()
        .map(|model| model.id.as_str())
        .collect()
}

#[cfg(test)]
mod tests {
    use rstest::rstest;

    use super::*;

    #[test]
    fn only_numeric_abi_zeros_omit_video_options() {
        assert_eq!(
            video_input_from_codes(1000, 0, 0.0, true, 0, 0, 0, 0),
            Ok(VideoInput::from_ms(1000))
        );
        assert_eq!(
            video_input(1000, "default", Some(0.0), true),
            Err(Error::InvalidVideoFps)
        );
        assert!(video_field_from_f64(Some(0.0)).is_err());
    }

    #[rstest]
    #[case(1.0, true)]
    #[case(4_294_967_295.0, true)]
    #[case(0.0, false)]
    #[case(-1.0, false)]
    #[case(1.5, false)]
    #[case(4_294_967_296.0, false)]
    #[case(f64::NAN, false)]
    #[case(f64::INFINITY, false)]
    fn image_sides_are_exact_integers(#[case] side: f64, #[case] ok: bool) {
        for (width, height) in [(side, 1.0), (1.0, side)] {
            let input = image_input_from_f64(width, height, ImageDetail::Auto);
            assert_eq!(input.is_ok(), ok, "{width}x{height}");
        }
    }

    #[rstest]
    #[case(0.0, Some(0))]
    #[case(9_007_199_254_740_991.0, Some(9_007_199_254_740_991))]
    #[case(9_007_199_254_740_992.0, None)]
    #[case(1e20, None)]
    #[case(-1.0, None)]
    #[case(1.5, None)]
    #[case(f64::NAN, None)]
    fn durations_are_safe_integers(#[case] ms: f64, #[case] expected: Option<u64>) {
        let input = audio_input_from_f64(ms).ok();
        assert_eq!(input.map(|input| input.duration_ms), expected);
    }

    #[cfg(feature = "estimate")]
    #[rstest]
    #[case(EstimateError::TextTooLong, messages::TEXT_TOO_LONG)]
    #[case(EstimateError::EmptyMessage, messages::EMPTY_MESSAGE)]
    fn estimate_error_messages_match(#[case] error: EstimateError, #[case] message: &str) {
        assert_eq!(format!("{error}"), message);
        assert_eq!(format!("{}", Error::from(error)), message);
    }
}
