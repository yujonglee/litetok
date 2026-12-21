//! Flat C ABI over `stopdividingbyfour-runtime` for C, Go (CGo), C# (P/Invoke), Java/Kotlin (JNI/FFM),
//! and other FFI hosts.
//!
//! All text and name inputs are passed as `(ptr, len)` UTF-8 byte slices without requiring NUL
//! termination; an empty slice (`len == 0`) may pass a null pointer. Returned strings point into
//! static read-only memory owned by the library and must not be freed.
//!
//! Every fallible function returns [`StopDividingByFourStatus`] and never unwinds across the FFI boundary.

// Module order matches cbindgen's declaration order in `include/stopdividingbyfour.h`.
mod status;

mod tokenizer;

#[cfg(feature = "estimate")]
mod estimate;

#[cfg(feature = "estimate")]
mod prefix;

#[cfg(feature = "exact")]
mod exact;

#[cfg(feature = "estimate")]
pub use estimate::{
    stopdividingbyfour_count_estimate, stopdividingbyfour_estimate_single_user,
    stopdividingbyfour_estimate_single_user_by_name, stopdividingbyfour_request_model_count,
    stopdividingbyfour_request_model_find, stopdividingbyfour_request_model_name,
};
#[cfg(feature = "exact")]
pub use exact::{stopdividingbyfour_count_exact, stopdividingbyfour_encode};
#[cfg(feature = "estimate")]
pub use prefix::{
    stopdividingbyfour_prefix_align, stopdividingbyfour_prefix_append,
    stopdividingbyfour_prefix_byte_len, stopdividingbyfour_prefix_estimate,
    stopdividingbyfour_prefix_init, stopdividingbyfour_prefix_size,
};
pub use status::{stopdividingbyfour_status_message, StopDividingByFourStatus};
pub use tokenizer::{
    stopdividingbyfour_tokenizer_count, stopdividingbyfour_tokenizer_family,
    stopdividingbyfour_tokenizer_find, stopdividingbyfour_tokenizer_name,
    stopdividingbyfour_tokenizer_supports_exact,
};
