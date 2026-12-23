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

mod media;

#[cfg(feature = "estimate")]
mod estimate;

#[cfg(feature = "estimate")]
mod prefix;

#[cfg(feature = "exact")]
mod exact;

#[cfg(feature = "estimate")]
pub use estimate::{
    stopdividingbyfour_count_estimate, stopdividingbyfour_estimate_chat_completions,
    stopdividingbyfour_estimate_messages, stopdividingbyfour_estimate_responses,
    stopdividingbyfour_estimate_text, stopdividingbyfour_request_model_count,
    stopdividingbyfour_request_model_find, stopdividingbyfour_request_model_name,
    StopDividingByFourRequestEstimate, StopDividingByFourTextEstimate,
    StopDividingByFourTextFallback,
};
#[cfg(feature = "exact")]
pub use exact::{stopdividingbyfour_count_exact, stopdividingbyfour_encode};
#[cfg(feature = "sniff")]
pub use media::stopdividingbyfour_image_dimensions;
pub use media::{
    stopdividingbyfour_audio_count, stopdividingbyfour_audio_spec_count,
    stopdividingbyfour_audio_spec_find, stopdividingbyfour_audio_spec_find_for_model,
    stopdividingbyfour_audio_spec_name, stopdividingbyfour_image_count,
    stopdividingbyfour_image_spec_count, stopdividingbyfour_image_spec_find,
    stopdividingbyfour_image_spec_find_for_model, stopdividingbyfour_image_spec_name,
    stopdividingbyfour_video_count, stopdividingbyfour_video_count_with_metadata,
    stopdividingbyfour_video_spec_count, stopdividingbyfour_video_spec_find,
    stopdividingbyfour_video_spec_find_for_model, stopdividingbyfour_video_spec_name,
    StopDividingByFourImageDetail, StopDividingByFourVideoResolution,
};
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
