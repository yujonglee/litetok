use stopdividingbyfour_providers as providers;
use stopdividingbyfour_runtime::{
    binding, estimate_text, request_models, RequestEstimate, TextFallback,
};

use crate::status::{map_error, slice_from_raw, StopDividingByFourStatus};
use crate::tokenizer::tokenizer_at;

/// Number of compiled-in single-user-message request models.
#[no_mangle]
pub extern "C" fn stopdividingbyfour_request_model_count() -> usize {
    request_models().len()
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
    match request_models().binary_search_by(|r| r.id.as_str().cmp(model_str)) {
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
    let Some(model) = request_models().get(index) else {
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

/// Why a raw-text estimate used substitute weights.
#[repr(i32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StopDividingByFourTextFallback {
    None = 0,
    NoEstimator = 1,
    UnknownModel = 2,
}

/// Raw text without message overhead. The estimator ID is a static UTF-8 slice.
#[repr(C)]
pub struct StopDividingByFourTextEstimate {
    pub count: usize,
    pub estimator: *const u8,
    pub estimator_len: usize,
    pub fallback: StopDividingByFourTextFallback,
}

/// Estimate raw text with a local fallback for unmapped models or unavailable weights.
///
/// # Safety
///
/// `model` and `text` must be readable for their respective lengths. `out` must be
/// non-null, aligned and writable. Only a successful call writes the result.
#[no_mangle]
pub unsafe extern "C" fn stopdividingbyfour_estimate_text(
    model: *const u8,
    model_len: usize,
    text: *const u8,
    text_len: usize,
    out: *mut StopDividingByFourTextEstimate,
) -> StopDividingByFourStatus {
    if out.is_null() {
        return StopDividingByFourStatus::NullPointer;
    }
    let model = match slice_from_raw(model, model_len) {
        Ok(bytes) => bytes,
        Err(status) => return status,
    };
    let Ok(id) = core::str::from_utf8(model) else {
        return StopDividingByFourStatus::InvalidUtf8;
    };
    let text = match slice_from_raw(text, text_len) {
        Ok(bytes) => bytes,
        Err(status) => return status,
    };
    let result = match estimate_text(id, text) {
        Ok(result) => result,
        Err(err) => return map_error(err),
    };
    let fallback = match result.fallback {
        None => StopDividingByFourTextFallback::None,
        Some(TextFallback::NoEstimator) => StopDividingByFourTextFallback::NoEstimator,
        Some(TextFallback::UnknownModel) => StopDividingByFourTextFallback::UnknownModel,
    };
    out.write(StopDividingByFourTextEstimate {
        count: result.count,
        estimator: result.estimator.as_ptr(),
        estimator_len: result.estimator.len(),
        fallback,
    });
    StopDividingByFourStatus::Ok
}

/// Estimated input tokens for a provider request, including framing.
#[repr(C)]
#[derive(Debug, Default, PartialEq, Eq)]
pub struct StopDividingByFourRequestEstimate {
    pub total: usize,
    pub text: usize,
    pub image: usize,
    pub audio: usize,
    pub overhead: usize,
    /// True for a model and request shape measured during training.
    pub calibrated: bool,
}

unsafe fn estimate_request(
    body: *const u8,
    len: usize,
    out: *mut StopDividingByFourRequestEstimate,
    estimate: fn(&str) -> providers::Result<RequestEstimate>,
) -> StopDividingByFourStatus {
    if out.is_null() {
        return StopDividingByFourStatus::NullPointer;
    }
    let bytes = match slice_from_raw(body, len) {
        Ok(bytes) => bytes,
        Err(status) => return status,
    };
    let Ok(json) = core::str::from_utf8(bytes) else {
        return StopDividingByFourStatus::InvalidUtf8;
    };
    let result = match estimate(json) {
        Ok(result) => result,
        Err(providers::Error::Runtime(err)) => return map_error(err.into()),
        Err(providers::Error::TextTooLong) => return StopDividingByFourStatus::TextTooLong,
        Err(_) => return StopDividingByFourStatus::InvalidRequest,
    };
    out.write(StopDividingByFourRequestEstimate {
        total: result.total(),
        text: result.tokens.text,
        image: result.tokens.image,
        audio: result.tokens.audio,
        overhead: result.tokens.overhead,
        calibrated: result.calibrated,
    });
    StopDividingByFourStatus::Ok
}

/// Estimate the input tokens of an Anthropic Messages JSON request.
///
/// # Safety
///
/// `body` must be readable for `len` bytes. `out` must be non-null, aligned and
/// writable. Only a successful call writes the result.
#[no_mangle]
pub unsafe extern "C" fn stopdividingbyfour_estimate_messages(
    body: *const u8,
    len: usize,
    out: *mut StopDividingByFourRequestEstimate,
) -> StopDividingByFourStatus {
    estimate_request(body, len, out, providers::estimate_messages)
}

/// Estimate the input tokens of an OpenAI Chat Completions JSON request.
///
/// # Safety
///
/// `body` must be readable for `len` bytes. `out` must be non-null, aligned and
/// writable. Only a successful call writes the result.
#[no_mangle]
pub unsafe extern "C" fn stopdividingbyfour_estimate_chat_completions(
    body: *const u8,
    len: usize,
    out: *mut StopDividingByFourRequestEstimate,
) -> StopDividingByFourStatus {
    estimate_request(body, len, out, providers::estimate_chat_completions)
}

/// Estimate the input tokens of an OpenAI Responses JSON request.
///
/// # Safety
///
/// `body` must be readable for `len` bytes. `out` must be non-null, aligned and
/// writable. Only a successful call writes the result.
#[no_mangle]
pub unsafe extern "C" fn stopdividingbyfour_estimate_responses(
    body: *const u8,
    len: usize,
    out: *mut StopDividingByFourRequestEstimate,
) -> StopDividingByFourStatus {
    estimate_request(body, len, out, providers::estimate_responses)
}
