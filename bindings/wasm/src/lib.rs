//! The WebAssembly module behind the `stopdividingbyfour` npm package's `stopdividingbyfour/wasm` entry: a C ABI over
//! `stopdividingbyfour-runtime`, called by `bindings/node/glue.js`.
//!
//! The module is built without `std`, an allocator or a panic message, which is most of what a
//! small Rust module otherwise carries. So the host owns the memory: it grows it, writes UTF-8
//! there and passes a pointer and a length. A tokenizer, media spec, or request model is its index
//! in the sorted list, which the host reads once and searches itself. A function that can fail
//! returns a negative code and the host supplies the message, the same text as
//! `stopdividingbyfour_runtime::binding::Error`.

#![cfg_attr(target_arch = "wasm32", no_std)]

mod abi;
#[cfg(target_arch = "wasm32")]
mod runtime;

pub use abi::{
    audio_spec_for_model, audio_specs, count_audio, count_estimate, count_image, count_video,
    image_details, image_formats, image_spec_for_model, image_specs, joint_add, joint_framing,
    joint_item, joint_new, joint_overhead, joint_text, prefix_append, prefix_estimate, prefix_new,
    prefix_size, request_models, sniff_audio, sniff_image, sniff_result, sniff_window, statuses,
    text_estimator_for_model, text_tokenizer_for_model, tokenizers, video_spec_for_model,
    video_specs,
};
