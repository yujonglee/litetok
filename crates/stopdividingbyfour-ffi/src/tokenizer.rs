use stopdividingbyfour_runtime::TextTokenizer;

use crate::status::{write_index, write_str, StopDividingByFourStatus};

#[inline]
pub(crate) fn tokenizer_at(index: usize) -> Option<TextTokenizer> {
    TextTokenizer::by_index(index)
}

/// Number of compiled-in text tokenizers. Valid tokenizer indices are
/// `0..stopdividingbyfour_tokenizer_count()`.
#[no_mangle]
pub extern "C" fn stopdividingbyfour_tokenizer_count() -> usize {
    TextTokenizer::all().len()
}

/// Looks up a text tokenizer by its UTF-8 registry name and writes its index to `out_index`.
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
    write_index(
        name,
        name_len,
        out_index,
        StopDividingByFourStatus::UnknownTokenizer,
        TextTokenizer::index_of,
    )
}

/// Writes a static UTF-8 slice `(out_ptr, out_len)` for the text tokenizer name at `index`.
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
    write_str(
        out_ptr,
        out_len,
        tokenizer_at(index).map(TextTokenizer::name),
        StopDividingByFourStatus::UnknownTokenizer,
    )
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
    write_str(
        out_ptr,
        out_len,
        tokenizer_at(index).map(|tok| tok.family().as_str()),
        StopDividingByFourStatus::UnknownTokenizer,
    )
}

/// Returns whether exact encoding (`stopdividingbyfour_count_exact`, `stopdividingbyfour_encode`) is available for
/// `index`. Returns `false` if `index` is out of range or `exact` is not compiled in.
#[no_mangle]
pub extern "C" fn stopdividingbyfour_tokenizer_supports_exact(index: usize) -> bool {
    tokenizer_at(index).is_some_and(TextTokenizer::supports_exact)
}
