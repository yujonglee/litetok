use core::ffi::c_char;

use stopdividingbyfour_runtime::binding::{self, ErrorKind};

/// Status code returned by fallible `stopdividingbyfour_*` C ABI functions.
#[repr(i32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StopDividingByFourStatus {
    /// Operation succeeded.
    Ok = 0,
    /// A required pointer argument was null.
    NullPointer = -1,
    /// Tokenizer name was not found or tokenizer index was out of bounds.
    UnknownTokenizer = -2,
    /// Model name was not found or model index was out of bounds.
    UnknownModel = -3,
    /// Input text (or accumulated prefix) exceeds `i32::MAX` bytes.
    TextTooLong = -4,
    /// Single-user-message estimate was called with empty text.
    EmptyMessage = -5,
    /// An input requiring UTF-8 received invalid bytes.
    InvalidUtf8 = -6,
    /// Exact encoding is not supported for this tokenizer in this build.
    ExactUnavailable = -7,
    /// Caller-provided output or state buffer is smaller than required.
    BufferTooSmall = -8,
    /// Image spec name was not found or spec index was out of bounds.
    UnknownImageSpec = -9,
    /// Audio spec name was not found or spec index was out of bounds.
    UnknownAudioSpec = -10,
    /// Model does not support the requested modality.
    UnsupportedModality = -11,
    /// Image width or height was zero.
    InvalidDimensions = -12,
    /// Image header bytes were unrecognized or malformed.
    InvalidImage = -13,
    /// Image detail value was not recognized.
    InvalidDetail = -14,
    /// Image header bytes ended before the dimensions.
    TruncatedImage = -15,
    /// The request body is malformed or contains unsupported content.
    InvalidRequest = -16,
    /// Video spec name or index was not found.
    UnknownVideoSpec = -17,
    /// Unsupported video resolution or frame rate.
    InvalidVideo = -18,
}

#[inline]
pub(crate) fn map_error(err: binding::Error) -> StopDividingByFourStatus {
    status_for(err.kind())
}

fn status_for(kind: ErrorKind) -> StopDividingByFourStatus {
    match kind {
        ErrorKind::UnknownTokenizer | ErrorKind::UnsupportedTokenizer => {
            StopDividingByFourStatus::UnknownTokenizer
        }
        ErrorKind::UnknownImageSpec => StopDividingByFourStatus::UnknownImageSpec,
        ErrorKind::UnknownVideoSpec => StopDividingByFourStatus::UnknownVideoSpec,
        ErrorKind::InvalidVideo => StopDividingByFourStatus::InvalidVideo,
        ErrorKind::UnknownAudioSpec => StopDividingByFourStatus::UnknownAudioSpec,
        ErrorKind::UnknownModel => StopDividingByFourStatus::UnknownModel,
        ErrorKind::UnsupportedModality => StopDividingByFourStatus::UnsupportedModality,
        // This ABI takes durations as `uint64_t`, so none is invalid.
        ErrorKind::InvalidDimensions | ErrorKind::InvalidDuration => {
            StopDividingByFourStatus::InvalidDimensions
        }
        ErrorKind::InvalidDetail => StopDividingByFourStatus::InvalidDetail,
        ErrorKind::ExactUnavailable => StopDividingByFourStatus::ExactUnavailable,
        ErrorKind::InvalidImage => StopDividingByFourStatus::InvalidImage,
        ErrorKind::TruncatedImage => StopDividingByFourStatus::TruncatedImage,
        ErrorKind::TextTooLong => StopDividingByFourStatus::TextTooLong,
        ErrorKind::EmptyMessage => StopDividingByFourStatus::EmptyMessage,
        ErrorKind::InvalidUtf8 => StopDividingByFourStatus::InvalidUtf8,
    }
}

#[inline]
pub(crate) unsafe fn slice_from_raw<'a>(
    ptr: *const u8,
    len: usize,
) -> Result<&'a [u8], StopDividingByFourStatus> {
    if len == 0 {
        return Ok(&[]);
    }
    if ptr.is_null() {
        return Err(StopDividingByFourStatus::NullPointer);
    }
    Ok(core::slice::from_raw_parts(ptr, len))
}

/// Returns a static, NUL-terminated English description for `status`.
#[no_mangle]
pub extern "C" fn stopdividingbyfour_status_message(
    status: StopDividingByFourStatus,
) -> *const c_char {
    let msg = match status {
        StopDividingByFourStatus::Ok => c"ok",
        StopDividingByFourStatus::NullPointer => c"null pointer argument",
        StopDividingByFourStatus::UnknownTokenizer => c"unknown tokenizer",
        StopDividingByFourStatus::UnknownModel => c"unknown model",
        StopDividingByFourStatus::TextTooLong => c"text is longer than the estimator accepts",
        StopDividingByFourStatus::EmptyMessage => c"expected a nonempty user message",
        StopDividingByFourStatus::InvalidUtf8 => c"text is not valid UTF-8",
        StopDividingByFourStatus::ExactUnavailable => c"tokenizer has no exact encoder",
        StopDividingByFourStatus::BufferTooSmall => c"buffer is smaller than required",
        StopDividingByFourStatus::UnknownImageSpec => c"unknown image spec",
        StopDividingByFourStatus::UnknownVideoSpec => c"unknown video spec",
        StopDividingByFourStatus::InvalidVideo => c"invalid video resolution or frame rate",
        StopDividingByFourStatus::UnknownAudioSpec => c"unknown audio spec",
        StopDividingByFourStatus::UnsupportedModality => {
            c"model does not support the requested modality"
        }
        StopDividingByFourStatus::InvalidDimensions => c"image dimensions must be positive",
        StopDividingByFourStatus::InvalidImage => c"invalid or unsupported image header",
        StopDividingByFourStatus::InvalidDetail => c"invalid image detail",
        StopDividingByFourStatus::TruncatedImage => c"image header is truncated",
        StopDividingByFourStatus::InvalidRequest => c"invalid or unsupported request body",
    };
    msg.as_ptr()
}
