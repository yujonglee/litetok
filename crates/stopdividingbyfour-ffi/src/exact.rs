use core::ptr;

use stopdividingbyfour_runtime::binding;

use crate::status::{map_error, slice_from_raw, StopDividingByFourStatus};
use crate::tokenizer::tokenizer_at;

/// Computes the exact token count for UTF-8 `text` using the tokenizer at `tokenizer`.
///
/// # Safety
///
/// - `text` must be valid for `text_len` bytes when `text_len > 0`.
/// - `out_tokens` must be non-null and writable.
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
