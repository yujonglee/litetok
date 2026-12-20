//! Flat C ABI over `litetok-runtime` for C, Go (CGo), C# (P/Invoke), Java/Kotlin (JNI/FFM),
//! and other FFI hosts.
//!
//! All text and name inputs are passed as `(ptr, len)` UTF-8 byte slices without requiring NUL
//! termination; an empty slice (`len == 0`) may pass a null pointer. Returned strings point into
//! static read-only memory owned by the library and must not be freed.
//!
//! Every fallible function returns [`LitetokStatus`] and never unwinds across the FFI boundary.

use core::ffi::c_char;
#[cfg(feature = "estimate")]
use core::mem::{align_of, size_of};
#[cfg(feature = "exact")]
use core::ptr;

#[cfg(any(feature = "estimate", feature = "exact"))]
use litetok_runtime::binding;
use litetok_runtime::Tokenizer;
#[cfg(feature = "estimate")]
use litetok_runtime::{request_estimator, request_estimators, PrefixEstimate};

#[cfg(feature = "estimate")]
const _: () = assert!(!core::mem::needs_drop::<PrefixEstimate>());

/// Status code returned by fallible `litetok_*` C ABI functions.
#[repr(i32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LitetokStatus {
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
fn map_error(err: binding::Error) -> LitetokStatus {
    match err {
        binding::Error::Runtime(litetok_runtime::Error::UnknownTokenizer { .. }) => {
            LitetokStatus::UnknownTokenizer
        }
        // `litetok-runtime`'s `exact` feature can be unified on by another workspace crate even
        // when `litetok-ffi`'s `exact` feature is off.
        #[allow(unreachable_patterns)]
        binding::Error::Runtime(_) => LitetokStatus::ExactUnavailable,
        binding::Error::TextTooLong => LitetokStatus::TextTooLong,
        binding::Error::UnknownModel(_) => LitetokStatus::UnknownModel,
        binding::Error::EmptyMessage => LitetokStatus::EmptyMessage,
        binding::Error::InvalidUtf8 => LitetokStatus::InvalidUtf8,
    }
}

#[inline]
unsafe fn slice_from_raw<'a>(ptr: *const u8, len: usize) -> Result<&'a [u8], LitetokStatus> {
    if len == 0 {
        return Ok(&[]);
    }
    if ptr.is_null() {
        return Err(LitetokStatus::NullPointer);
    }
    Ok(core::slice::from_raw_parts(ptr, len))
}

#[inline]
fn tokenizer_at(index: usize) -> Option<Tokenizer> {
    Tokenizer::by_index(index)
}

/// Returns a static, NUL-terminated English description for `status`.
#[no_mangle]
pub extern "C" fn litetok_status_message(status: LitetokStatus) -> *const c_char {
    let msg = match status {
        LitetokStatus::Ok => c"ok",
        LitetokStatus::NullPointer => c"null pointer argument",
        LitetokStatus::UnknownTokenizer => c"unknown tokenizer",
        LitetokStatus::UnknownModel => c"unknown single-user-message model",
        LitetokStatus::TextTooLong => c"text is longer than the estimator accepts",
        LitetokStatus::EmptyMessage => c"expected a nonempty user message",
        LitetokStatus::InvalidUtf8 => c"text is not valid UTF-8",
        LitetokStatus::ExactUnavailable => c"tokenizer has no exact encoder",
        LitetokStatus::BufferTooSmall => c"buffer is smaller than required",
    };
    msg.as_ptr()
}

/// Number of compiled-in tokenizers. Valid tokenizer indices are `0..litetok_tokenizer_count()`.
#[no_mangle]
pub extern "C" fn litetok_tokenizer_count() -> usize {
    Tokenizer::all().len()
}

/// Looks up a tokenizer by its UTF-8 registry name and writes its index to `out_index`.
///
/// # Safety
///
/// - `name` must be valid for `name_len` bytes when `name_len > 0`.
/// - `out_index` must be non-null and writable.
#[no_mangle]
pub unsafe extern "C" fn litetok_tokenizer_find(
    name: *const u8,
    name_len: usize,
    out_index: *mut usize,
) -> LitetokStatus {
    if out_index.is_null() {
        return LitetokStatus::NullPointer;
    }
    let bytes = match slice_from_raw(name, name_len) {
        Ok(b) => b,
        Err(status) => return status,
    };
    let Ok(name_str) = core::str::from_utf8(bytes) else {
        return LitetokStatus::UnknownTokenizer;
    };
    match Tokenizer::index_of(name_str) {
        Some(index) => {
            *out_index = index;
            LitetokStatus::Ok
        }
        None => LitetokStatus::UnknownTokenizer,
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
pub unsafe extern "C" fn litetok_tokenizer_name(
    index: usize,
    out_ptr: *mut *const u8,
    out_len: *mut usize,
) -> LitetokStatus {
    if out_ptr.is_null() || out_len.is_null() {
        return LitetokStatus::NullPointer;
    }
    let Some(tok) = tokenizer_at(index) else {
        return LitetokStatus::UnknownTokenizer;
    };
    let name = tok.name();
    *out_ptr = name.as_ptr();
    *out_len = name.len();
    LitetokStatus::Ok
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
pub unsafe extern "C" fn litetok_tokenizer_family(
    index: usize,
    out_ptr: *mut *const u8,
    out_len: *mut usize,
) -> LitetokStatus {
    if out_ptr.is_null() || out_len.is_null() {
        return LitetokStatus::NullPointer;
    }
    let Some(tok) = tokenizer_at(index) else {
        return LitetokStatus::UnknownTokenizer;
    };
    let family = tok.family().as_str();
    *out_ptr = family.as_ptr();
    *out_len = family.len();
    LitetokStatus::Ok
}

/// Returns whether exact encoding (`litetok_count_exact`, `litetok_encode`) is available for
/// `index`. Returns `false` if `index` is out of range or `exact` is not compiled in.
#[no_mangle]
pub extern "C" fn litetok_tokenizer_supports_exact(index: usize) -> bool {
    tokenizer_at(index).is_some_and(Tokenizer::supports_exact)
}

/// Number of compiled-in single-user-message request models.
#[cfg(feature = "estimate")]
#[no_mangle]
pub extern "C" fn litetok_request_model_count() -> usize {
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
pub unsafe extern "C" fn litetok_request_model_find(
    model: *const u8,
    model_len: usize,
    out_index: *mut usize,
) -> LitetokStatus {
    if out_index.is_null() {
        return LitetokStatus::NullPointer;
    }
    let bytes = match slice_from_raw(model, model_len) {
        Ok(b) => b,
        Err(status) => return status,
    };
    let Ok(model_str) = core::str::from_utf8(bytes) else {
        return LitetokStatus::UnknownModel;
    };
    let requests = request_estimators();
    match requests.binary_search_by(|r| r.id.as_str().cmp(model_str)) {
        Ok(index) => {
            *out_index = index;
            LitetokStatus::Ok
        }
        Err(_) => LitetokStatus::UnknownModel,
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
pub unsafe extern "C" fn litetok_request_model_name(
    index: usize,
    out_ptr: *mut *const u8,
    out_len: *mut usize,
) -> LitetokStatus {
    if out_ptr.is_null() || out_len.is_null() {
        return LitetokStatus::NullPointer;
    }
    let Some(model) = request_estimators().get(index) else {
        return LitetokStatus::UnknownModel;
    };
    let id = model.id.as_str();
    *out_ptr = id.as_ptr();
    *out_len = id.len();
    LitetokStatus::Ok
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
pub unsafe extern "C" fn litetok_count_estimate(
    tokenizer: usize,
    text: *const u8,
    text_len: usize,
    out_tokens: *mut usize,
) -> LitetokStatus {
    if out_tokens.is_null() {
        return LitetokStatus::NullPointer;
    }
    let Some(tok) = tokenizer_at(tokenizer) else {
        return LitetokStatus::UnknownTokenizer;
    };
    let bytes = match slice_from_raw(text, text_len) {
        Ok(b) => b,
        Err(status) => return status,
    };
    match binding::count_estimate(tok, bytes) {
        Ok(tokens) => {
            *out_tokens = tokens;
            LitetokStatus::Ok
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
pub unsafe extern "C" fn litetok_estimate_single_user(
    model: usize,
    text: *const u8,
    text_len: usize,
    out_tokens: *mut usize,
) -> LitetokStatus {
    if out_tokens.is_null() {
        return LitetokStatus::NullPointer;
    }
    let Some(estimator) = request_estimators().get(model) else {
        return LitetokStatus::UnknownModel;
    };
    let bytes = match slice_from_raw(text, text_len) {
        Ok(b) => b,
        Err(status) => return status,
    };
    if bytes.len() > i32::MAX as usize {
        return LitetokStatus::TextTooLong;
    }
    match estimator.estimate_bytes(bytes) {
        Some(tokens) => {
            *out_tokens = tokens;
            LitetokStatus::Ok
        }
        None => LitetokStatus::EmptyMessage,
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
pub unsafe extern "C" fn litetok_estimate_single_user_by_name(
    model: *const u8,
    model_len: usize,
    text: *const u8,
    text_len: usize,
    out_tokens: *mut usize,
) -> LitetokStatus {
    if out_tokens.is_null() {
        return LitetokStatus::NullPointer;
    }
    let model_bytes = match slice_from_raw(model, model_len) {
        Ok(b) => b,
        Err(status) => return status,
    };
    let Ok(model_str) = core::str::from_utf8(model_bytes) else {
        return LitetokStatus::UnknownModel;
    };
    let text_bytes = match slice_from_raw(text, text_len) {
        Ok(b) => b,
        Err(status) => return status,
    };
    let Some(estimator) = request_estimator(model_str) else {
        return LitetokStatus::UnknownModel;
    };
    if text_bytes.len() > i32::MAX as usize {
        return LitetokStatus::TextTooLong;
    }
    match estimator.estimate_bytes(text_bytes) {
        Some(tokens) => {
            *out_tokens = tokens;
            LitetokStatus::Ok
        }
        None => LitetokStatus::EmptyMessage,
    }
}

/// Size in bytes required for a caller-owned `PrefixEstimate` state buffer.
///
/// Copying the initialized byte buffer forks the checkpoint with no heap allocation or teardown.
#[cfg(feature = "estimate")]
#[no_mangle]
pub extern "C" fn litetok_prefix_size() -> usize {
    size_of::<PrefixEstimate>()
}

/// Natural alignment in bytes of `PrefixEstimate`.
///
/// All `litetok_prefix_*` functions accept any byte alignment via unaligned reads/writes, so
/// callers may use ordinary byte arrays if desired.
#[cfg(feature = "estimate")]
#[no_mangle]
pub extern "C" fn litetok_prefix_align() -> usize {
    align_of::<PrefixEstimate>()
}

/// Initializes an empty `PrefixEstimate` checkpoint for `tokenizer` into `state`.
///
/// # Safety
///
/// `state` must be non-null and writable for `state_len` bytes.
#[cfg(feature = "estimate")]
#[no_mangle]
pub unsafe extern "C" fn litetok_prefix_init(
    tokenizer: usize,
    state: *mut u8,
    state_len: usize,
) -> LitetokStatus {
    if state.is_null() {
        return LitetokStatus::NullPointer;
    }
    if state_len < size_of::<PrefixEstimate>() {
        return LitetokStatus::BufferTooSmall;
    }
    let Some(tok) = tokenizer_at(tokenizer) else {
        return LitetokStatus::UnknownTokenizer;
    };
    state.cast::<PrefixEstimate>().write_unaligned(tok.prefix());
    LitetokStatus::Ok
}

/// Appends `suffix` bytes to an initialized `PrefixEstimate` checkpoint in `state`.
///
/// If appending would exceed `i32::MAX` bytes, returns [`LitetokStatus::TextTooLong`] and leaves
/// `state` unchanged.
///
/// # Safety
///
/// - `state` must point to at least `litetok_prefix_size()` bytes initialized by
///   [`litetok_prefix_init`] (or copied from one).
/// - `suffix` must be valid for `suffix_len` bytes when `suffix_len > 0`.
#[cfg(feature = "estimate")]
#[no_mangle]
pub unsafe extern "C" fn litetok_prefix_append(
    state: *mut u8,
    state_len: usize,
    suffix: *const u8,
    suffix_len: usize,
) -> LitetokStatus {
    if state.is_null() {
        return LitetokStatus::NullPointer;
    }
    if state_len < size_of::<PrefixEstimate>() {
        return LitetokStatus::BufferTooSmall;
    }
    let bytes = match slice_from_raw(suffix, suffix_len) {
        Ok(b) => b,
        Err(status) => return status,
    };
    if bytes.is_empty() {
        return LitetokStatus::Ok;
    }
    let ptr = state.cast::<PrefixEstimate>();
    if ptr.is_aligned() {
        match binding::append(&mut *ptr, bytes) {
            Ok(()) => LitetokStatus::Ok,
            Err(err) => map_error(err),
        }
    } else {
        let mut prefix = ptr.read_unaligned();
        match binding::append(&mut prefix, bytes) {
            Ok(()) => {
                ptr.write_unaligned(prefix);
                LitetokStatus::Ok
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
/// - `state` must point to at least `litetok_prefix_size()` bytes initialized by
///   [`litetok_prefix_init`] (or copied from one).
/// - `out_tokens` must be non-null and writable.
#[cfg(feature = "estimate")]
#[no_mangle]
pub unsafe extern "C" fn litetok_prefix_estimate(
    state: *const u8,
    state_len: usize,
    out_tokens: *mut usize,
) -> LitetokStatus {
    if state.is_null() || out_tokens.is_null() {
        return LitetokStatus::NullPointer;
    }
    if state_len < size_of::<PrefixEstimate>() {
        return LitetokStatus::BufferTooSmall;
    }
    let ptr = state.cast::<PrefixEstimate>();
    *out_tokens = if ptr.is_aligned() {
        (*ptr).estimate()
    } else {
        ptr.read_unaligned().estimate()
    };
    LitetokStatus::Ok
}

/// Reads the accumulated UTF-8 byte length of an initialized `PrefixEstimate` checkpoint into
/// `out_len`.
///
/// # Safety
///
/// - `state` must point to at least `litetok_prefix_size()` bytes initialized by
///   [`litetok_prefix_init`] (or copied from one).
/// - `out_len` must be non-null and writable.
#[cfg(feature = "estimate")]
#[no_mangle]
pub unsafe extern "C" fn litetok_prefix_byte_len(
    state: *const u8,
    state_len: usize,
    out_len: *mut usize,
) -> LitetokStatus {
    if state.is_null() || out_len.is_null() {
        return LitetokStatus::NullPointer;
    }
    if state_len < size_of::<PrefixEstimate>() {
        return LitetokStatus::BufferTooSmall;
    }
    let ptr = state.cast::<PrefixEstimate>();
    *out_len = if ptr.is_aligned() {
        (*ptr).byte_len()
    } else {
        ptr.read_unaligned().byte_len()
    };
    LitetokStatus::Ok
}

/// Computes the exact token count for UTF-8 `text` using the tokenizer at `tokenizer`.
///
/// # Safety
///
/// - `text` must be valid for `text_len` bytes when `text_len > 0`.
/// - `out_tokens` must be non-null and writable.
#[cfg(feature = "exact")]
#[no_mangle]
pub unsafe extern "C" fn litetok_count_exact(
    tokenizer: usize,
    text: *const u8,
    text_len: usize,
    out_tokens: *mut usize,
) -> LitetokStatus {
    if out_tokens.is_null() {
        return LitetokStatus::NullPointer;
    }
    let Some(tok) = tokenizer_at(tokenizer) else {
        return LitetokStatus::UnknownTokenizer;
    };
    let bytes = match slice_from_raw(text, text_len) {
        Ok(b) => b,
        Err(status) => return status,
    };
    match binding::count_exact(tok, bytes) {
        Ok(tokens) => {
            *out_tokens = tokens;
            LitetokStatus::Ok
        }
        Err(err) => map_error(err),
    }
}

/// Encodes UTF-8 `text` into token IDs written to `out_ids`.
///
/// Always writes the required number of token IDs to `out_len` on valid input. If `out_cap` is
/// smaller than the encoded length, returns [`LitetokStatus::BufferTooSmall`] without writing to
/// `out_ids`; callers may pass `out_ids = NULL, out_cap = 0` to measure first.
///
/// # Safety
///
/// - `text` must be valid for `text_len` bytes when `text_len > 0`.
/// - `out_ids` must be valid for `out_cap` `u32` elements when `out_cap > 0`.
/// - `out_len` must be non-null and writable.
#[cfg(feature = "exact")]
#[no_mangle]
pub unsafe extern "C" fn litetok_encode(
    tokenizer: usize,
    text: *const u8,
    text_len: usize,
    out_ids: *mut u32,
    out_cap: usize,
    out_len: *mut usize,
) -> LitetokStatus {
    if out_len.is_null() || (out_cap > 0 && out_ids.is_null()) {
        return LitetokStatus::NullPointer;
    }
    let Some(tok) = tokenizer_at(tokenizer) else {
        return LitetokStatus::UnknownTokenizer;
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
        return LitetokStatus::BufferTooSmall;
    }
    if !ids.is_empty() {
        ptr::copy_nonoverlapping(ids.as_ptr(), out_ids, ids.len());
    }
    LitetokStatus::Ok
}

#[cfg(test)]
mod tests {
    use core::ffi::CStr;
    use core::ptr;

    use super::*;

    #[test]
    fn status_messages_are_nonempty() {
        for status in [
            LitetokStatus::Ok,
            LitetokStatus::NullPointer,
            LitetokStatus::UnknownTokenizer,
            LitetokStatus::UnknownModel,
            LitetokStatus::TextTooLong,
            LitetokStatus::EmptyMessage,
            LitetokStatus::InvalidUtf8,
            LitetokStatus::ExactUnavailable,
            LitetokStatus::BufferTooSmall,
        ] {
            let msg = unsafe { CStr::from_ptr(litetok_status_message(status)) }
                .to_str()
                .unwrap();
            assert!(!msg.is_empty());
        }
    }

    #[test]
    fn tokenizer_discovery_and_lookup() {
        let count = litetok_tokenizer_count();
        assert_eq!(count, Tokenizer::all().len());
        assert!(count > 0);

        for index in 0..count {
            let mut name_ptr = ptr::null();
            let mut name_len = 0;
            assert_eq!(
                unsafe { litetok_tokenizer_name(index, &mut name_ptr, &mut name_len) },
                LitetokStatus::Ok
            );
            let name = unsafe { core::slice::from_raw_parts(name_ptr, name_len) };

            let mut found = usize::MAX;
            assert_eq!(
                unsafe { litetok_tokenizer_find(name.as_ptr(), name.len(), &mut found) },
                LitetokStatus::Ok
            );
            assert_eq!(found, index);

            let mut fam_ptr = ptr::null();
            let mut fam_len = 0;
            assert_eq!(
                unsafe { litetok_tokenizer_family(index, &mut fam_ptr, &mut fam_len) },
                LitetokStatus::Ok
            );
            assert!(fam_len > 0);
        }

        let mut found = 0;
        let bad = b"not_a_tokenizer";
        assert_eq!(
            unsafe { litetok_tokenizer_find(bad.as_ptr(), bad.len(), &mut found) },
            LitetokStatus::UnknownTokenizer
        );
        assert_eq!(
            unsafe { litetok_tokenizer_find(ptr::null(), 0, &mut found) },
            LitetokStatus::UnknownTokenizer
        );
        assert_eq!(
            unsafe { litetok_tokenizer_find(bad.as_ptr(), bad.len(), ptr::null_mut()) },
            LitetokStatus::NullPointer
        );
        assert!(!litetok_tokenizer_supports_exact(count));
    }

    #[cfg(feature = "estimate")]
    #[test]
    fn estimate_and_prefix_match_runtime() {
        let mut idx = 0;
        let name = b"o200k_base";
        assert_eq!(
            unsafe { litetok_tokenizer_find(name.as_ptr(), name.len(), &mut idx) },
            LitetokStatus::Ok
        );
        let tok = Tokenizer::from_name("o200k_base").unwrap();

        let text = b"Hello, world! 12345 \xe4\xbd\xa0\xe5\xa5\xbd";
        let mut est = 0;
        assert_eq!(
            unsafe { litetok_count_estimate(idx, text.as_ptr(), text.len(), &mut est) },
            LitetokStatus::Ok
        );
        assert_eq!(est, tok.count_estimate_bytes(text));

        // Null pointer with zero length is valid and returns 0.
        assert_eq!(
            unsafe { litetok_count_estimate(idx, ptr::null(), 0, &mut est) },
            LitetokStatus::Ok
        );
        assert_eq!(est, 0);

        // Null pointer with nonzero length fails cleanly.
        assert_eq!(
            unsafe { litetok_count_estimate(idx, ptr::null(), 5, &mut est) },
            LitetokStatus::NullPointer
        );

        // Prefix checkpoint works even on an unaligned byte buffer.
        let size = litetok_prefix_size();
        assert!(size > 0);
        assert!(litetok_prefix_align() > 0);

        let mut raw = vec![0u8; size + 1];
        let buf = &mut raw[1..];
        assert_eq!(
            unsafe { litetok_prefix_init(idx, buf.as_mut_ptr(), size - 1) },
            LitetokStatus::BufferTooSmall
        );
        assert_eq!(
            unsafe { litetok_prefix_init(idx, buf.as_mut_ptr(), size) },
            LitetokStatus::Ok
        );

        let part1 = b"Hello, ";
        let part2 = b"world! 12345 \xe4\xbd\xa0\xe5\xa5\xbd";
        assert_eq!(
            unsafe { litetok_prefix_append(buf.as_mut_ptr(), size, part1.as_ptr(), part1.len()) },
            LitetokStatus::Ok
        );

        // Fork by copying bytes.
        let mut forked = buf.to_vec();
        assert_eq!(
            unsafe { litetok_prefix_append(buf.as_mut_ptr(), size, part2.as_ptr(), part2.len()) },
            LitetokStatus::Ok
        );

        let mut full_est = 0;
        let mut full_len = 0;
        assert_eq!(
            unsafe { litetok_prefix_estimate(buf.as_ptr(), size, &mut full_est) },
            LitetokStatus::Ok
        );
        assert_eq!(
            unsafe { litetok_prefix_byte_len(buf.as_ptr(), size, &mut full_len) },
            LitetokStatus::Ok
        );
        assert_eq!(full_est, tok.count_estimate_bytes(text));
        assert_eq!(full_len, text.len());

        // Forked copy is unaffected.
        let mut fork_est = 0;
        assert_eq!(
            unsafe { litetok_prefix_estimate(forked.as_ptr(), size, &mut fork_est) },
            LitetokStatus::Ok
        );
        assert_eq!(fork_est, tok.count_estimate_bytes(part1));
        assert_eq!(
            unsafe { litetok_prefix_append(forked.as_mut_ptr(), size, ptr::null(), 0) },
            LitetokStatus::Ok
        );

        // Aligned buffer exercises the zero-copy fast path.
        let mut aligned = vec![0usize; size.div_ceil(size_of::<usize>())];
        let aligned_ptr = aligned.as_mut_ptr().cast::<u8>();
        assert_eq!(
            unsafe { litetok_prefix_init(idx, aligned_ptr, size) },
            LitetokStatus::Ok
        );
        assert_eq!(
            unsafe { litetok_prefix_append(aligned_ptr, size, part1.as_ptr(), part1.len()) },
            LitetokStatus::Ok
        );
        assert_eq!(
            unsafe { litetok_prefix_append(aligned_ptr, size, part2.as_ptr(), part2.len()) },
            LitetokStatus::Ok
        );
        let mut aligned_est = 0;
        let mut aligned_len = 0;
        assert_eq!(
            unsafe { litetok_prefix_estimate(aligned_ptr, size, &mut aligned_est) },
            LitetokStatus::Ok
        );
        assert_eq!(
            unsafe { litetok_prefix_byte_len(aligned_ptr, size, &mut aligned_len) },
            LitetokStatus::Ok
        );
        assert_eq!(aligned_est, tok.count_estimate_bytes(text));
        assert_eq!(aligned_len, text.len());
    }

    #[cfg(feature = "estimate")]
    #[test]
    fn request_models_and_single_user() {
        let count = litetok_request_model_count();
        assert_eq!(count, request_estimators().len());
        if count == 0 {
            return;
        }

        let mut name_ptr = ptr::null();
        let mut name_len = 0;
        assert_eq!(
            unsafe { litetok_request_model_name(0, &mut name_ptr, &mut name_len) },
            LitetokStatus::Ok
        );
        let name = unsafe { core::slice::from_raw_parts(name_ptr, name_len) };

        let mut found = usize::MAX;
        assert_eq!(
            unsafe { litetok_request_model_find(name.as_ptr(), name.len(), &mut found) },
            LitetokStatus::Ok
        );
        assert_eq!(found, 0);

        let text = b"Explain FFI in one sentence.";
        let mut by_idx = 0;
        let mut by_name = 0;
        assert_eq!(
            unsafe { litetok_estimate_single_user(0, text.as_ptr(), text.len(), &mut by_idx) },
            LitetokStatus::Ok
        );
        assert_eq!(
            unsafe {
                litetok_estimate_single_user_by_name(
                    name.as_ptr(),
                    name.len(),
                    text.as_ptr(),
                    text.len(),
                    &mut by_name,
                )
            },
            LitetokStatus::Ok
        );
        assert_eq!(by_idx, by_name);
        assert!(by_idx > 0);

        // Empty message returns EmptyMessage.
        assert_eq!(
            unsafe { litetok_estimate_single_user(0, ptr::null(), 0, &mut by_idx) },
            LitetokStatus::EmptyMessage
        );
    }

    #[cfg(feature = "exact")]
    #[test]
    fn exact_count_and_encode() {
        let mut idx = 0;
        let name = b"o200k_base";
        assert_eq!(
            unsafe { litetok_tokenizer_find(name.as_ptr(), name.len(), &mut idx) },
            LitetokStatus::Ok
        );
        assert!(litetok_tokenizer_supports_exact(idx));

        let text = b"Hello, world!";
        let mut count = 0;
        assert_eq!(
            unsafe { litetok_count_exact(idx, text.as_ptr(), text.len(), &mut count) },
            LitetokStatus::Ok
        );
        assert_eq!(count, 4);

        // Measure first with null buffer and zero cap.
        let mut len = 0;
        assert_eq!(
            unsafe { litetok_encode(idx, text.as_ptr(), text.len(), ptr::null_mut(), 0, &mut len) },
            LitetokStatus::BufferTooSmall
        );
        assert_eq!(len, 4);

        let mut ids = vec![0u32; len];
        assert_eq!(
            unsafe {
                litetok_encode(
                    idx,
                    text.as_ptr(),
                    text.len(),
                    ids.as_mut_ptr(),
                    ids.len(),
                    &mut len,
                )
            },
            LitetokStatus::Ok
        );
        assert_eq!(ids, [13225, 11, 2375, 0]);

        // Invalid UTF-8 fails cleanly.
        let bad_utf8 = [0xff, 0xfe];
        assert_eq!(
            unsafe { litetok_count_exact(idx, bad_utf8.as_ptr(), bad_utf8.len(), &mut count) },
            LitetokStatus::InvalidUtf8
        );
    }
}
