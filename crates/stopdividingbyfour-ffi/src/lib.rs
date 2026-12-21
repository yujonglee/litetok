//! Flat C ABI over `stopdividingbyfour-runtime` for C, Go (CGo), C# (P/Invoke), Java/Kotlin (JNI/FFM),
//! and other FFI hosts.
//!
//! All text and name inputs are passed as `(ptr, len)` UTF-8 byte slices without requiring NUL
//! termination; an empty slice (`len == 0`) may pass a null pointer. Returned strings point into
//! static read-only memory owned by the library and must not be freed.
//!
//! Every fallible function returns [`StopDividingByFourStatus`] and never unwinds across the FFI boundary.

use core::ffi::c_char;
#[cfg(feature = "estimate")]
use core::mem::{align_of, size_of};
#[cfg(feature = "exact")]
use core::ptr;

#[cfg(any(feature = "estimate", feature = "exact"))]
use stopdividingbyfour_runtime::binding;
use stopdividingbyfour_runtime::Tokenizer;
#[cfg(feature = "estimate")]
use stopdividingbyfour_runtime::{request_estimators, PrefixEstimate};

#[cfg(feature = "estimate")]
const _: () = assert!(!core::mem::needs_drop::<PrefixEstimate>());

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
fn map_error(err: binding::Error) -> StopDividingByFourStatus {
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
unsafe fn slice_from_raw<'a>(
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

#[inline]
fn tokenizer_at(index: usize) -> Option<Tokenizer> {
    Tokenizer::by_index(index)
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

/// Number of compiled-in tokenizers. Valid tokenizer indices are `0..stopdividingbyfour_tokenizer_count()`.
#[no_mangle]
pub extern "C" fn stopdividingbyfour_tokenizer_count() -> usize {
    Tokenizer::all().len()
}

/// Looks up a tokenizer by its UTF-8 registry name and writes its index to `out_index`.
///
/// # Safety
///
/// - `name` must be valid for `name_len` bytes when `name_len > 0`.
/// - `out_index` must be non-null and writable.
#[no_mangle]
pub unsafe extern "C" fn stopdividingbyfour_tokenizer_find(
    name: *const u8,
    name_len: usize,
    out_index: *mut usize,
) -> StopDividingByFourStatus {
    if out_index.is_null() {
        return StopDividingByFourStatus::NullPointer;
    }
    let bytes = match slice_from_raw(name, name_len) {
        Ok(b) => b,
        Err(status) => return status,
    };
    let Ok(name_str) = core::str::from_utf8(bytes) else {
        return StopDividingByFourStatus::UnknownTokenizer;
    };
    match Tokenizer::index_of(name_str) {
        Some(index) => {
            *out_index = index;
            StopDividingByFourStatus::Ok
        }
        None => StopDividingByFourStatus::UnknownTokenizer,
    }
}

/// Writes a static UTF-8 slice `(out_ptr, out_len)` for the tokenizer name at `index`.
///
/// The returned bytes are not NUL-terminated and must not be freed.
///
/// # Safety
///
/// `out_ptr` and `out_len` must be non-null and writable.
#[no_mangle]
pub unsafe extern "C" fn stopdividingbyfour_tokenizer_name(
    index: usize,
    out_ptr: *mut *const u8,
    out_len: *mut usize,
) -> StopDividingByFourStatus {
    if out_ptr.is_null() || out_len.is_null() {
        return StopDividingByFourStatus::NullPointer;
    }
    let Some(tok) = tokenizer_at(index) else {
        return StopDividingByFourStatus::UnknownTokenizer;
    };
    let name = tok.name();
    *out_ptr = name.as_ptr();
    *out_len = name.len();
    StopDividingByFourStatus::Ok
}

/// Writes a static UTF-8 slice `(out_ptr, out_len)` for the tokenizer family at `index`
/// (e.g. `"bpe"`).
///
/// The returned bytes are not NUL-terminated and must not be freed.
///
/// # Safety
///
/// `out_ptr` and `out_len` must be non-null and writable.
#[no_mangle]
pub unsafe extern "C" fn stopdividingbyfour_tokenizer_family(
    index: usize,
    out_ptr: *mut *const u8,
    out_len: *mut usize,
) -> StopDividingByFourStatus {
    if out_ptr.is_null() || out_len.is_null() {
        return StopDividingByFourStatus::NullPointer;
    }
    let Some(tok) = tokenizer_at(index) else {
        return StopDividingByFourStatus::UnknownTokenizer;
    };
    let family = tok.family().as_str();
    *out_ptr = family.as_ptr();
    *out_len = family.len();
    StopDividingByFourStatus::Ok
}

/// Returns whether exact encoding (`stopdividingbyfour_count_exact`, `stopdividingbyfour_encode`) is available for
/// `index`. Returns `false` if `index` is out of range or `exact` is not compiled in.
#[no_mangle]
pub extern "C" fn stopdividingbyfour_tokenizer_supports_exact(index: usize) -> bool {
    tokenizer_at(index).is_some_and(Tokenizer::supports_exact)
}

/// Number of compiled-in single-user-message request models.
#[cfg(feature = "estimate")]
#[no_mangle]
pub extern "C" fn stopdividingbyfour_request_model_count() -> usize {
    request_estimators().len()
}

/// Looks up a single-user-message request model by provider model ID and writes its index to
/// `out_index`.
///
/// # Safety
///
/// - `model` must be valid for `model_len` bytes when `model_len > 0`.
/// - `out_index` must be non-null and writable.
#[cfg(feature = "estimate")]
#[no_mangle]
pub unsafe extern "C" fn stopdividingbyfour_request_model_find(
    model: *const u8,
    model_len: usize,
    out_index: *mut usize,
) -> StopDividingByFourStatus {
    if out_index.is_null() {
        return StopDividingByFourStatus::NullPointer;
    }
    let bytes = match slice_from_raw(model, model_len) {
        Ok(b) => b,
        Err(status) => return status,
    };
    let Ok(model_str) = core::str::from_utf8(bytes) else {
        return StopDividingByFourStatus::UnknownModel;
    };
    let requests = request_estimators();
    match requests.binary_search_by(|r| r.id.as_str().cmp(model_str)) {
        Ok(index) => {
            *out_index = index;
            StopDividingByFourStatus::Ok
        }
        Err(_) => StopDividingByFourStatus::UnknownModel,
    }
}

/// Writes a static UTF-8 slice `(out_ptr, out_len)` for the request model ID at `index`.
///
/// The returned bytes are not NUL-terminated and must not be freed.
///
/// # Safety
///
/// `out_ptr` and `out_len` must be non-null and writable.
#[cfg(feature = "estimate")]
#[no_mangle]
pub unsafe extern "C" fn stopdividingbyfour_request_model_name(
    index: usize,
    out_ptr: *mut *const u8,
    out_len: *mut usize,
) -> StopDividingByFourStatus {
    if out_ptr.is_null() || out_len.is_null() {
        return StopDividingByFourStatus::NullPointer;
    }
    let Some(model) = request_estimators().get(index) else {
        return StopDividingByFourStatus::UnknownModel;
    };
    let id = model.id.as_str();
    *out_ptr = id.as_ptr();
    *out_len = id.len();
    StopDividingByFourStatus::Ok
}

/// Estimates the token count for `text` using the tokenizer at `tokenizer`, writing the count to
/// `out_tokens`.
///
/// # Safety
///
/// - `text` must be valid for `text_len` bytes when `text_len > 0`.
/// - `out_tokens` must be non-null and writable.
#[cfg(feature = "estimate")]
#[no_mangle]
pub unsafe extern "C" fn stopdividingbyfour_count_estimate(
    tokenizer: usize,
    text: *const u8,
    text_len: usize,
    out_tokens: *mut usize,
) -> StopDividingByFourStatus {
    if out_tokens.is_null() {
        return StopDividingByFourStatus::NullPointer;
    }
    let Some(tok) = tokenizer_at(tokenizer) else {
        return StopDividingByFourStatus::UnknownTokenizer;
    };
    let bytes = match slice_from_raw(text, text_len) {
        Ok(b) => b,
        Err(status) => return status,
    };
    match binding::count_estimate(tok, bytes) {
        Ok(tokens) => {
            *out_tokens = tokens;
            StopDividingByFourStatus::Ok
        }
        Err(err) => map_error(err),
    }
}

/// Estimates total input tokens for one nonempty user message using the request model at `model`.
///
/// # Safety
///
/// - `text` must be valid for `text_len` bytes when `text_len > 0`.
/// - `out_tokens` must be non-null and writable.
#[cfg(feature = "estimate")]
#[no_mangle]
pub unsafe extern "C" fn stopdividingbyfour_estimate_single_user(
    model: usize,
    text: *const u8,
    text_len: usize,
    out_tokens: *mut usize,
) -> StopDividingByFourStatus {
    if out_tokens.is_null() {
        return StopDividingByFourStatus::NullPointer;
    }
    let Some(estimator) = request_estimators().get(model) else {
        return StopDividingByFourStatus::UnknownModel;
    };
    let bytes = match slice_from_raw(text, text_len) {
        Ok(b) => b,
        Err(status) => return status,
    };
    match binding::estimate_single_user_with(estimator, bytes) {
        Ok(tokens) => {
            *out_tokens = tokens;
            StopDividingByFourStatus::Ok
        }
        Err(err) => map_error(err),
    }
}

/// Estimates total input tokens for one nonempty user message by provider model ID.
///
/// # Safety
///
/// - `model` must be valid for `model_len` bytes when `model_len > 0`.
/// - `text` must be valid for `text_len` bytes when `text_len > 0`.
/// - `out_tokens` must be non-null and writable.
#[cfg(feature = "estimate")]
#[no_mangle]
pub unsafe extern "C" fn stopdividingbyfour_estimate_single_user_by_name(
    model: *const u8,
    model_len: usize,
    text: *const u8,
    text_len: usize,
    out_tokens: *mut usize,
) -> StopDividingByFourStatus {
    if out_tokens.is_null() {
        return StopDividingByFourStatus::NullPointer;
    }
    let model_bytes = match slice_from_raw(model, model_len) {
        Ok(b) => b,
        Err(status) => return status,
    };
    let Ok(model_str) = core::str::from_utf8(model_bytes) else {
        return StopDividingByFourStatus::UnknownModel;
    };
    let text_bytes = match slice_from_raw(text, text_len) {
        Ok(b) => b,
        Err(status) => return status,
    };
    match binding::estimate_single_user(model_str, text_bytes) {
        Ok(tokens) => {
            *out_tokens = tokens;
            StopDividingByFourStatus::Ok
        }
        Err(err) => map_error(err),
    }
}

/// Size in bytes required for a caller-owned `PrefixEstimate` state buffer.
///
/// Copying the initialized byte buffer forks the checkpoint with no heap allocation or teardown.
#[cfg(feature = "estimate")]
#[no_mangle]
pub extern "C" fn stopdividingbyfour_prefix_size() -> usize {
    size_of::<PrefixEstimate>()
}

/// Natural alignment in bytes of `PrefixEstimate`.
///
/// All `stopdividingbyfour_prefix_*` functions accept any byte alignment via unaligned reads/writes, so
/// callers may use ordinary byte arrays if desired.
#[cfg(feature = "estimate")]
#[no_mangle]
pub extern "C" fn stopdividingbyfour_prefix_align() -> usize {
    align_of::<PrefixEstimate>()
}

/// Initializes an empty `PrefixEstimate` checkpoint for `tokenizer` into `state`.
///
/// # Safety
///
/// `state` must be non-null and writable for `state_len` bytes.
#[cfg(feature = "estimate")]
#[no_mangle]
pub unsafe extern "C" fn stopdividingbyfour_prefix_init(
    tokenizer: usize,
    state: *mut u8,
    state_len: usize,
) -> StopDividingByFourStatus {
    if state.is_null() {
        return StopDividingByFourStatus::NullPointer;
    }
    if state_len < size_of::<PrefixEstimate>() {
        return StopDividingByFourStatus::BufferTooSmall;
    }
    let Some(tok) = tokenizer_at(tokenizer) else {
        return StopDividingByFourStatus::UnknownTokenizer;
    };
    state.cast::<PrefixEstimate>().write_unaligned(tok.prefix());
    StopDividingByFourStatus::Ok
}

/// Appends `suffix` bytes to an initialized `PrefixEstimate` checkpoint in `state`.
///
/// If appending would exceed `i32::MAX` bytes, returns [`StopDividingByFourStatus::TextTooLong`] and leaves
/// `state` unchanged.
///
/// # Safety
///
/// - `state` must point to at least `stopdividingbyfour_prefix_size()` bytes initialized by
///   [`stopdividingbyfour_prefix_init`] (or copied from one).
/// - `suffix` must be valid for `suffix_len` bytes when `suffix_len > 0`.
#[cfg(feature = "estimate")]
#[no_mangle]
pub unsafe extern "C" fn stopdividingbyfour_prefix_append(
    state: *mut u8,
    state_len: usize,
    suffix: *const u8,
    suffix_len: usize,
) -> StopDividingByFourStatus {
    if state.is_null() {
        return StopDividingByFourStatus::NullPointer;
    }
    if state_len < size_of::<PrefixEstimate>() {
        return StopDividingByFourStatus::BufferTooSmall;
    }
    let bytes = match slice_from_raw(suffix, suffix_len) {
        Ok(b) => b,
        Err(status) => return status,
    };
    if bytes.is_empty() {
        return StopDividingByFourStatus::Ok;
    }
    let ptr = state.cast::<PrefixEstimate>();
    if ptr.is_aligned() {
        match binding::append(&mut *ptr, bytes) {
            Ok(()) => StopDividingByFourStatus::Ok,
            Err(err) => map_error(err),
        }
    } else {
        let mut prefix = ptr.read_unaligned();
        match binding::append(&mut prefix, bytes) {
            Ok(()) => {
                ptr.write_unaligned(prefix);
                StopDividingByFourStatus::Ok
            }
            Err(err) => map_error(err),
        }
    }
}

/// Reads the estimated token count for an initialized `PrefixEstimate` checkpoint into
/// `out_tokens`.
///
/// # Safety
///
/// - `state` must point to at least `stopdividingbyfour_prefix_size()` bytes initialized by
///   [`stopdividingbyfour_prefix_init`] (or copied from one).
/// - `out_tokens` must be non-null and writable.
#[cfg(feature = "estimate")]
#[no_mangle]
pub unsafe extern "C" fn stopdividingbyfour_prefix_estimate(
    state: *const u8,
    state_len: usize,
    out_tokens: *mut usize,
) -> StopDividingByFourStatus {
    if state.is_null() || out_tokens.is_null() {
        return StopDividingByFourStatus::NullPointer;
    }
    if state_len < size_of::<PrefixEstimate>() {
        return StopDividingByFourStatus::BufferTooSmall;
    }
    let ptr = state.cast::<PrefixEstimate>();
    *out_tokens = if ptr.is_aligned() {
        (*ptr).estimate()
    } else {
        ptr.read_unaligned().estimate()
    };
    StopDividingByFourStatus::Ok
}

/// Reads the accumulated UTF-8 byte length of an initialized `PrefixEstimate` checkpoint into
/// `out_len`.
///
/// # Safety
///
/// - `state` must point to at least `stopdividingbyfour_prefix_size()` bytes initialized by
///   [`stopdividingbyfour_prefix_init`] (or copied from one).
/// - `out_len` must be non-null and writable.
#[cfg(feature = "estimate")]
#[no_mangle]
pub unsafe extern "C" fn stopdividingbyfour_prefix_byte_len(
    state: *const u8,
    state_len: usize,
    out_len: *mut usize,
) -> StopDividingByFourStatus {
    if state.is_null() || out_len.is_null() {
        return StopDividingByFourStatus::NullPointer;
    }
    if state_len < size_of::<PrefixEstimate>() {
        return StopDividingByFourStatus::BufferTooSmall;
    }
    let ptr = state.cast::<PrefixEstimate>();
    *out_len = if ptr.is_aligned() {
        (*ptr).byte_len()
    } else {
        ptr.read_unaligned().byte_len()
    };
    StopDividingByFourStatus::Ok
}

/// Computes the exact token count for UTF-8 `text` using the tokenizer at `tokenizer`.
///
/// # Safety
///
/// - `text` must be valid for `text_len` bytes when `text_len > 0`.
/// - `out_tokens` must be non-null and writable.
#[cfg(feature = "exact")]
#[no_mangle]
pub unsafe extern "C" fn stopdividingbyfour_count_exact(
    tokenizer: usize,
    text: *const u8,
    text_len: usize,
    out_tokens: *mut usize,
) -> StopDividingByFourStatus {
    if out_tokens.is_null() {
        return StopDividingByFourStatus::NullPointer;
    }
    let Some(tok) = tokenizer_at(tokenizer) else {
        return StopDividingByFourStatus::UnknownTokenizer;
    };
    let bytes = match slice_from_raw(text, text_len) {
        Ok(b) => b,
        Err(status) => return status,
    };
    match binding::count_exact(tok, bytes) {
        Ok(tokens) => {
            *out_tokens = tokens;
            StopDividingByFourStatus::Ok
        }
        Err(err) => map_error(err),
    }
}

/// Encodes UTF-8 `text` into token IDs written to `out_ids`.
///
/// Always writes the required number of token IDs to `out_len` on valid input. If `out_cap` is
/// smaller than the encoded length, returns [`StopDividingByFourStatus::BufferTooSmall`] without writing to
/// `out_ids`; callers may pass `out_ids = NULL, out_cap = 0` to measure first.
///
/// # Safety
///
/// - `text` must be valid for `text_len` bytes when `text_len > 0`.
/// - `out_ids` must be valid for `out_cap` `u32` elements when `out_cap > 0`.
/// - `out_len` must be non-null and writable.
#[cfg(feature = "exact")]
#[no_mangle]
pub unsafe extern "C" fn stopdividingbyfour_encode(
    tokenizer: usize,
    text: *const u8,
    text_len: usize,
    out_ids: *mut u32,
    out_cap: usize,
    out_len: *mut usize,
) -> StopDividingByFourStatus {
    if out_len.is_null() || (out_cap > 0 && out_ids.is_null()) {
        return StopDividingByFourStatus::NullPointer;
    }
    let Some(tok) = tokenizer_at(tokenizer) else {
        return StopDividingByFourStatus::UnknownTokenizer;
    };
    let bytes = match slice_from_raw(text, text_len) {
        Ok(b) => b,
        Err(status) => return status,
    };
    let ids = match binding::encode(tok, bytes) {
        Ok(ids) => ids,
        Err(err) => return map_error(err),
    };
    *out_len = ids.len();
    if out_cap < ids.len() {
        return StopDividingByFourStatus::BufferTooSmall;
    }
    if !ids.is_empty() {
        ptr::copy_nonoverlapping(ids.as_ptr(), out_ids, ids.len());
    }
    StopDividingByFourStatus::Ok
}

#[cfg(test)]
mod tests {
    use core::ffi::CStr;
    use core::ptr;

    use super::*;

    #[test]
    fn status_messages_are_nonempty() {
        for status in [
            StopDividingByFourStatus::Ok,
            StopDividingByFourStatus::NullPointer,
            StopDividingByFourStatus::UnknownTokenizer,
            StopDividingByFourStatus::UnknownModel,
            StopDividingByFourStatus::TextTooLong,
            StopDividingByFourStatus::EmptyMessage,
            StopDividingByFourStatus::InvalidUtf8,
            StopDividingByFourStatus::ExactUnavailable,
            StopDividingByFourStatus::BufferTooSmall,
        ] {
            let msg = unsafe { CStr::from_ptr(stopdividingbyfour_status_message(status)) }
                .to_str()
                .unwrap();
            assert!(!msg.is_empty());
        }
    }

    #[test]
    fn tokenizer_discovery_and_lookup() {
        let count = stopdividingbyfour_tokenizer_count();
        assert_eq!(count, Tokenizer::all().len());
        assert!(count > 0);

        for index in 0..count {
            let mut name_ptr = ptr::null();
            let mut name_len = 0;
            assert_eq!(
                unsafe { stopdividingbyfour_tokenizer_name(index, &mut name_ptr, &mut name_len) },
                StopDividingByFourStatus::Ok
            );
            let name = unsafe { core::slice::from_raw_parts(name_ptr, name_len) };

            let mut found = usize::MAX;
            assert_eq!(
                unsafe { stopdividingbyfour_tokenizer_find(name.as_ptr(), name.len(), &mut found) },
                StopDividingByFourStatus::Ok
            );
            assert_eq!(found, index);

            let mut fam_ptr = ptr::null();
            let mut fam_len = 0;
            assert_eq!(
                unsafe { stopdividingbyfour_tokenizer_family(index, &mut fam_ptr, &mut fam_len) },
                StopDividingByFourStatus::Ok
            );
            assert!(fam_len > 0);
        }

        let mut found = 0;
        let bad = b"not_a_tokenizer";
        assert_eq!(
            unsafe { stopdividingbyfour_tokenizer_find(bad.as_ptr(), bad.len(), &mut found) },
            StopDividingByFourStatus::UnknownTokenizer
        );
        assert_eq!(
            unsafe { stopdividingbyfour_tokenizer_find(ptr::null(), 0, &mut found) },
            StopDividingByFourStatus::UnknownTokenizer
        );
        assert_eq!(
            unsafe { stopdividingbyfour_tokenizer_find(bad.as_ptr(), bad.len(), ptr::null_mut()) },
            StopDividingByFourStatus::NullPointer
        );
        assert!(!stopdividingbyfour_tokenizer_supports_exact(count));
    }

    #[cfg(feature = "estimate")]
    #[test]
    fn estimate_and_prefix_match_runtime() {
        let mut idx = 0;
        let name = b"o200k_base";
        assert_eq!(
            unsafe { stopdividingbyfour_tokenizer_find(name.as_ptr(), name.len(), &mut idx) },
            StopDividingByFourStatus::Ok
        );
        let tok = Tokenizer::from_name("o200k_base").unwrap();

        let text = b"Hello, world! 12345 \xe4\xbd\xa0\xe5\xa5\xbd";
        let mut est = 0;
        assert_eq!(
            unsafe { stopdividingbyfour_count_estimate(idx, text.as_ptr(), text.len(), &mut est) },
            StopDividingByFourStatus::Ok
        );
        assert_eq!(est, tok.count_estimate_bytes(text));

        // Null pointer with zero length is valid and returns 0.
        assert_eq!(
            unsafe { stopdividingbyfour_count_estimate(idx, ptr::null(), 0, &mut est) },
            StopDividingByFourStatus::Ok
        );
        assert_eq!(est, 0);

        // Null pointer with nonzero length fails cleanly.
        assert_eq!(
            unsafe { stopdividingbyfour_count_estimate(idx, ptr::null(), 5, &mut est) },
            StopDividingByFourStatus::NullPointer
        );

        // Prefix checkpoint works even on an unaligned byte buffer.
        let size = stopdividingbyfour_prefix_size();
        assert!(size > 0);
        assert!(stopdividingbyfour_prefix_align() > 0);

        let mut raw = vec![0u8; size + 1];
        let buf = &mut raw[1..];
        assert_eq!(
            unsafe { stopdividingbyfour_prefix_init(idx, buf.as_mut_ptr(), size - 1) },
            StopDividingByFourStatus::BufferTooSmall
        );
        assert_eq!(
            unsafe { stopdividingbyfour_prefix_init(idx, buf.as_mut_ptr(), size) },
            StopDividingByFourStatus::Ok
        );

        let part1 = b"Hello, ";
        let part2 = b"world! 12345 \xe4\xbd\xa0\xe5\xa5\xbd";
        assert_eq!(
            unsafe {
                stopdividingbyfour_prefix_append(
                    buf.as_mut_ptr(),
                    size,
                    part1.as_ptr(),
                    part1.len(),
                )
            },
            StopDividingByFourStatus::Ok
        );

        // Fork by copying bytes.
        let mut forked = buf.to_vec();
        assert_eq!(
            unsafe {
                stopdividingbyfour_prefix_append(
                    buf.as_mut_ptr(),
                    size,
                    part2.as_ptr(),
                    part2.len(),
                )
            },
            StopDividingByFourStatus::Ok
        );

        let mut full_est = 0;
        let mut full_len = 0;
        assert_eq!(
            unsafe { stopdividingbyfour_prefix_estimate(buf.as_ptr(), size, &mut full_est) },
            StopDividingByFourStatus::Ok
        );
        assert_eq!(
            unsafe { stopdividingbyfour_prefix_byte_len(buf.as_ptr(), size, &mut full_len) },
            StopDividingByFourStatus::Ok
        );
        assert_eq!(full_est, tok.count_estimate_bytes(text));
        assert_eq!(full_len, text.len());

        // Forked copy is unaffected.
        let mut fork_est = 0;
        assert_eq!(
            unsafe { stopdividingbyfour_prefix_estimate(forked.as_ptr(), size, &mut fork_est) },
            StopDividingByFourStatus::Ok
        );
        assert_eq!(fork_est, tok.count_estimate_bytes(part1));
        assert_eq!(
            unsafe { stopdividingbyfour_prefix_append(forked.as_mut_ptr(), size, ptr::null(), 0) },
            StopDividingByFourStatus::Ok
        );

        // Aligned buffer exercises the zero-copy fast path.
        let mut aligned = vec![0usize; size.div_ceil(size_of::<usize>())];
        let aligned_ptr = aligned.as_mut_ptr().cast::<u8>();
        assert_eq!(
            unsafe { stopdividingbyfour_prefix_init(idx, aligned_ptr, size) },
            StopDividingByFourStatus::Ok
        );
        assert_eq!(
            unsafe {
                stopdividingbyfour_prefix_append(aligned_ptr, size, part1.as_ptr(), part1.len())
            },
            StopDividingByFourStatus::Ok
        );
        assert_eq!(
            unsafe {
                stopdividingbyfour_prefix_append(aligned_ptr, size, part2.as_ptr(), part2.len())
            },
            StopDividingByFourStatus::Ok
        );
        let mut aligned_est = 0;
        let mut aligned_len = 0;
        assert_eq!(
            unsafe { stopdividingbyfour_prefix_estimate(aligned_ptr, size, &mut aligned_est) },
            StopDividingByFourStatus::Ok
        );
        assert_eq!(
            unsafe { stopdividingbyfour_prefix_byte_len(aligned_ptr, size, &mut aligned_len) },
            StopDividingByFourStatus::Ok
        );
        assert_eq!(aligned_est, tok.count_estimate_bytes(text));
        assert_eq!(aligned_len, text.len());
    }

    #[cfg(feature = "estimate")]
    #[test]
    fn request_models_and_single_user() {
        let count = stopdividingbyfour_request_model_count();
        assert_eq!(count, request_estimators().len());
        if count == 0 {
            return;
        }

        let mut name_ptr = ptr::null();
        let mut name_len = 0;
        assert_eq!(
            unsafe { stopdividingbyfour_request_model_name(0, &mut name_ptr, &mut name_len) },
            StopDividingByFourStatus::Ok
        );
        let name = unsafe { core::slice::from_raw_parts(name_ptr, name_len) };

        let mut found = usize::MAX;
        assert_eq!(
            unsafe { stopdividingbyfour_request_model_find(name.as_ptr(), name.len(), &mut found) },
            StopDividingByFourStatus::Ok
        );
        assert_eq!(found, 0);

        let text = b"Explain FFI in one sentence.";
        let mut by_idx = 0;
        let mut by_name = 0;
        assert_eq!(
            unsafe {
                stopdividingbyfour_estimate_single_user(0, text.as_ptr(), text.len(), &mut by_idx)
            },
            StopDividingByFourStatus::Ok
        );
        assert_eq!(
            unsafe {
                stopdividingbyfour_estimate_single_user_by_name(
                    name.as_ptr(),
                    name.len(),
                    text.as_ptr(),
                    text.len(),
                    &mut by_name,
                )
            },
            StopDividingByFourStatus::Ok
        );
        assert_eq!(by_idx, by_name);
        assert!(by_idx > 0);

        // Empty message returns EmptyMessage.
        assert_eq!(
            unsafe { stopdividingbyfour_estimate_single_user(0, ptr::null(), 0, &mut by_idx) },
            StopDividingByFourStatus::EmptyMessage
        );
    }

    #[cfg(feature = "exact")]
    #[test]
    fn exact_count_and_encode() {
        let mut idx = 0;
        let name = b"o200k_base";
        assert_eq!(
            unsafe { stopdividingbyfour_tokenizer_find(name.as_ptr(), name.len(), &mut idx) },
            StopDividingByFourStatus::Ok
        );
        assert!(stopdividingbyfour_tokenizer_supports_exact(idx));

        let text = b"Hello, world!";
        let mut count = 0;
        assert_eq!(
            unsafe { stopdividingbyfour_count_exact(idx, text.as_ptr(), text.len(), &mut count) },
            StopDividingByFourStatus::Ok
        );
        assert_eq!(count, 4);

        // Measure first with null buffer and zero cap.
        let mut len = 0;
        assert_eq!(
            unsafe {
                stopdividingbyfour_encode(
                    idx,
                    text.as_ptr(),
                    text.len(),
                    ptr::null_mut(),
                    0,
                    &mut len,
                )
            },
            StopDividingByFourStatus::BufferTooSmall
        );
        assert_eq!(len, 4);

        let mut ids = vec![0u32; len];
        assert_eq!(
            unsafe {
                stopdividingbyfour_encode(
                    idx,
                    text.as_ptr(),
                    text.len(),
                    ids.as_mut_ptr(),
                    ids.len(),
                    &mut len,
                )
            },
            StopDividingByFourStatus::Ok
        );
        assert_eq!(ids, [13225, 11, 2375, 0]);

        // Invalid UTF-8 fails cleanly.
        let bad_utf8 = [0xff, 0xfe];
        assert_eq!(
            unsafe {
                stopdividingbyfour_count_exact(idx, bad_utf8.as_ptr(), bad_utf8.len(), &mut count)
            },
            StopDividingByFourStatus::InvalidUtf8
        );
    }
}
