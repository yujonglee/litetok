use core::mem::{align_of, size_of};

use stopdividingbyfour_runtime::{binding, PrefixEstimate};

use crate::status::{map_error, slice_from_raw, StopDividingByFourStatus};
use crate::tokenizer::tokenizer_at;

const _: () = assert!(!core::mem::needs_drop::<PrefixEstimate>());

/// Size in bytes required for a caller-owned `PrefixEstimate` state buffer.
///
/// Copying the initialized byte buffer forks the checkpoint with no heap allocation or teardown.
#[no_mangle]
pub extern "C" fn stopdividingbyfour_prefix_size() -> usize {
    size_of::<PrefixEstimate>()
}

/// Natural alignment in bytes of `PrefixEstimate`.
///
/// All `stopdividingbyfour_prefix_*` functions accept any byte alignment via unaligned reads/writes, so
/// callers may use ordinary byte arrays if desired.
#[no_mangle]
pub extern "C" fn stopdividingbyfour_prefix_align() -> usize {
    align_of::<PrefixEstimate>()
}

/// Initializes an empty `PrefixEstimate` checkpoint for `tokenizer` into `state`.
///
/// # Safety
///
/// `state` must be non-null and writable for `state_len` bytes.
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
