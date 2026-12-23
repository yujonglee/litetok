use core::ffi::{c_char, CStr};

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
    /// Reserved for empty single-user messages. Currently unused by the C ABI.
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
    /// Video metadata is missing or invalid, or the options are unsupported by this model.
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

/// The input must be readable for `len` bytes and non-null output must be writable.
pub(crate) unsafe fn write_index(
    ptr: *const u8,
    len: usize,
    out_index: *mut usize,
    missing: StopDividingByFourStatus,
    find: impl FnOnce(&str) -> Option<usize>,
) -> StopDividingByFourStatus {
    if out_index.is_null() {
        return StopDividingByFourStatus::NullPointer;
    }
    let bytes = match slice_from_raw(ptr, len) {
        Ok(bytes) => bytes,
        Err(status) => return status,
    };
    let Ok(name) = core::str::from_utf8(bytes) else {
        return StopDividingByFourStatus::InvalidUtf8;
    };
    let Some(index) = find(name) else {
        return missing;
    };
    *out_index = index;
    StopDividingByFourStatus::Ok
}

/// Both non-null output pointers must be writable.
pub(crate) unsafe fn write_str(
    out_ptr: *mut *const u8,
    out_len: *mut usize,
    value: Option<&'static str>,
    missing: StopDividingByFourStatus,
) -> StopDividingByFourStatus {
    if out_ptr.is_null() || out_len.is_null() {
        return StopDividingByFourStatus::NullPointer;
    }
    let Some(value) = value else {
        return missing;
    };
    *out_ptr = value.as_ptr();
    *out_len = value.len();
    StopDividingByFourStatus::Ok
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

use StopDividingByFourStatus as Status;

const MESSAGES: &[(Status, &CStr)] = &[
    (Status::Ok, c"ok"),
    (Status::NullPointer, c"null pointer argument"),
    (Status::UnknownTokenizer, c"unknown tokenizer"),
    (Status::UnknownModel, c"unknown model"),
    (
        Status::TextTooLong,
        c"text is longer than the estimator accepts",
    ),
    (Status::EmptyMessage, c"expected a nonempty user message"),
    (Status::InvalidUtf8, c"input is not valid UTF-8"),
    (Status::ExactUnavailable, c"tokenizer has no exact encoder"),
    (Status::BufferTooSmall, c"buffer is smaller than required"),
    (Status::UnknownImageSpec, c"unknown image spec"),
    (Status::UnknownAudioSpec, c"unknown audio spec"),
    (
        Status::UnsupportedModality,
        c"model does not support the requested modality",
    ),
    (
        Status::InvalidDimensions,
        c"image dimensions must be positive",
    ),
    (Status::InvalidImage, c"invalid or unsupported image header"),
    (Status::InvalidDetail, c"invalid image detail"),
    (Status::TruncatedImage, c"image header is truncated"),
    (
        Status::InvalidRequest,
        c"invalid or unsupported request body",
    ),
    (Status::UnknownVideoSpec, c"unknown video spec"),
    (
        Status::InvalidVideo,
        c"missing or invalid video metadata or unsupported sampling options",
    ),
];

/// Returns a static, NUL-terminated English description for `status`,
/// or "unknown status" for an unrecognized integer.
#[no_mangle]
pub extern "C" fn stopdividingbyfour_status_message(status: i32) -> *const c_char {
    MESSAGES
        .iter()
        .find(|(code, _)| *code as i32 == status)
        .map_or(c"unknown status", |(_, message)| *message)
        .as_ptr()
}
