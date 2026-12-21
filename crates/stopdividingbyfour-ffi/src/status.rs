use core::ffi::c_char;

#[cfg(any(feature = "estimate", feature = "exact"))]
use stopdividingbyfour_runtime::binding;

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
    /// Request model name was not found or model index was out of bounds.
    UnknownModel = -3,
    /// Input text (or accumulated prefix) exceeds `i32::MAX` bytes.
    TextTooLong = -4,
    /// Single-user-message estimate was called with empty text.
    EmptyMessage = -5,
    /// Exact encoding received bytes that are not valid UTF-8.
    InvalidUtf8 = -6,
    /// Exact encoding is not supported for this tokenizer in this build.
    ExactUnavailable = -7,
    /// Caller-provided output or state buffer is smaller than required.
    BufferTooSmall = -8,
}

#[cfg(any(feature = "estimate", feature = "exact"))]
#[inline]
pub(crate) fn map_error(err: binding::Error) -> StopDividingByFourStatus {
    match err {
        binding::Error::Runtime(stopdividingbyfour_runtime::Error::UnknownTokenizer { .. }) => {
            StopDividingByFourStatus::UnknownTokenizer
        }
        // `stopdividingbyfour-runtime`'s `exact` feature can be unified on by another workspace crate even
        // when `stopdividingbyfour-ffi`'s `exact` feature is off.
        #[allow(unreachable_patterns)]
        binding::Error::Runtime(_) => StopDividingByFourStatus::ExactUnavailable,
        binding::Error::TextTooLong => StopDividingByFourStatus::TextTooLong,
        binding::Error::UnknownModel(_) => StopDividingByFourStatus::UnknownModel,
        binding::Error::EmptyMessage => StopDividingByFourStatus::EmptyMessage,
        binding::Error::InvalidUtf8 => StopDividingByFourStatus::InvalidUtf8,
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
        StopDividingByFourStatus::UnknownModel => c"unknown single-user-message model",
        StopDividingByFourStatus::TextTooLong => c"text is longer than the estimator accepts",
        StopDividingByFourStatus::EmptyMessage => c"expected a nonempty user message",
        StopDividingByFourStatus::InvalidUtf8 => c"text is not valid UTF-8",
        StopDividingByFourStatus::ExactUnavailable => c"tokenizer has no exact encoder",
        StopDividingByFourStatus::BufferTooSmall => c"buffer is smaller than required",
    };
    msg.as_ptr()
}
