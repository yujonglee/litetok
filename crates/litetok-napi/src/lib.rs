//! napi-rs classes and functions for litetok, for any Node addon to export.
//!
//! This crate is an implementation detail. Run `cargo add litetok --features napi`
//! to use [`litetok::napi`](https://docs.rs/litetok/latest/litetok/#reexport.napi).
//!
//! Every `#[cfg]` that depends on `estimate` or `exact` is in this crate,
//! so the JavaScript surface always matches the runtime the host compiled,
//! whatever features the host crate has itself.
//!
//! napi-rs registers every `#[napi]` item linked into an addon, so there is no register call.
//! The host only has to reference this crate, or the linker drops it:
//!
//! ```ignore
//! // A whole addon, as the `litetok` npm package is, or one line in an existing addon.
//! pub use litetok::napi::*;
//! ```
//!
//! The exports land on the addon's own module object: `Tokenizer`, `PrefixEstimate`,
//! `tokenizers`, `estimateSingleUser` and `requestModels`.
//!
//! Text to count crosses as a `Uint8Array` of UTF-8 and never as a string, because Node
//! transcodes a string for an addon far slower than `TextEncoder` writes the same bytes. The
//! host's JavaScript encodes: `tokenizer.countEstimate(new TextEncoder().encode(text))`, or
//! `encodeInto` a reused buffer as the `litetok` npm package does. Invalid sequences are counted
//! byte by byte.
//!
//! [`Tokenizer`] and `PrefixEstimate` (with the `estimate` feature) are plain Rust types, so a host's
//! `#[napi]` functions can accept or return them and reach the runtime value with `inner()`.

mod error;
mod functions;
#[cfg(feature = "estimate")]
mod prefix;
mod tokenizer;

/// The napi-rs this crate was built against. A host must link the same one.
pub use napi;

pub use error::{Error, Result};
pub use functions::tokenizers;
#[cfg(feature = "estimate")]
pub use functions::{estimate_single_user, request_models};
#[cfg(feature = "estimate")]
pub use prefix::PrefixEstimate;
pub use tokenizer::Tokenizer;
