//! PyO3 classes and functions for stopdividingbyfour, for any extension module to register.
//!
//! This crate is an implementation detail. Run `cargo add stopdividingbyfour --features pyo3`
//! to use [`stopdividingbyfour::pyo3`](https://docs.rs/stopdividingbyfour/latest/stopdividingbyfour/#reexport.pyo3).
//!
//! Every `#[cfg]` that depends on `estimate`, `exact`, `sniff`, or `providers` is in this crate,
//! never in a macro expansion, so the Python surface always matches the runtime
//! the host compiled, whatever features the host crate has itself.

mod error;
mod functions;
mod macros;
mod media;
mod module;
#[cfg(feature = "estimate")]
mod prefix;
#[cfg(feature = "providers")]
mod providers;
mod tokenizer;

/// The PyO3 this crate was built against. A host must link the same one.
pub use pyo3;

pub use error::{Error, Result};
#[cfg(feature = "sniff")]
pub use functions::image_dimensions;
pub use functions::{audio_specs, image_specs, tokenizers, video_specs};
#[cfg(feature = "estimate")]
pub use functions::{estimate_text, request_models, TextEstimate};
#[cfg(feature = "sniff")]
pub use media::ImageDimensions;
pub use media::{AudioCounter, ImageCounter, Model, TokenBreakdown, VideoCounter};
pub use module::{register, register_as, submodule};
#[cfg(feature = "estimate")]
pub use prefix::PrefixEstimate;
#[cfg(feature = "providers")]
pub use providers::{
    estimate_chat_completions, estimate_messages, estimate_responses, Estimator, Registry,
    RequestEstimate,
};
pub use tokenizer::TextTokenizer;
