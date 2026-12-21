use stopdividingbyfour_runtime::{binding, request_estimators};

use crate::status::{map_error, slice_from_raw, StopDividingByFourStatus};
use crate::tokenizer::tokenizer_at;

/// Number of compiled-in single-user-message request models.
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
