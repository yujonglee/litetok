//! napi-rs classes and functions for stopdividingbyfour, for any Node addon to export.
//!
//! This crate is an implementation detail. Run `cargo add stopdividingbyfour --features napi`
//! to use [`stopdividingbyfour::napi`](https://docs.rs/stopdividingbyfour/latest/stopdividingbyfour/#reexport.napi).
//!
//! Every `#[cfg]` that depends on `estimate`, `exact`, `sniff`, or `providers` is in this crate,
//! so the JavaScript surface always matches the runtime the host compiled,
//! whatever features the host crate has itself.

// The #[napi] macros write declarations while compiling this crate. Track the CLI's
// output folder here too, so a new declaration cache rebuilds the bridge with the addon.
const _: Option<&str> = option_env!("NAPI_TYPE_DEF_TMP_FOLDER");

mod error;
mod functions;
mod media;
#[cfg(feature = "estimate")]
mod prefix;
#[cfg(feature = "providers")]
mod providers;
mod tokenizer;

/// The napi-rs this crate was built against. A host must link the same one.
pub use napi;

pub use error::{Error, Result};
#[cfg(feature = "sniff")]
pub use functions::image_dimensions;
pub use functions::{audio_specs, image_specs, tokenizers, video_specs};
#[cfg(feature = "estimate")]
pub use functions::{estimate_text, request_models, TextEstimate};
#[cfg(feature = "sniff")]
pub use media::ImageDimensions;
pub use media::{AudioCounter, ImageCounter, Model, VideoCounter, VideoMetadata};
#[cfg(feature = "estimate")]
pub use prefix::PrefixEstimate;
#[cfg(feature = "providers")]
pub use providers::{
    estimate_chat_completions, estimate_messages, estimate_responses, CustomModel, Estimator,
    Framing, RequestEstimate, ToolFraming,
};
pub use tokenizer::TextTokenizer;
