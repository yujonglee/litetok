//! Token counts selected by tokenizer name or model ID: a fast estimate, or the tokenizer's real
//! encoding.
//!
//! ```
//! use stopdividingbyfour::Tokenizer;
//! # #[cfg(feature = "estimate")]
//! if let Ok(tokenizer) = Tokenizer::from_model("gpt-4o") {
//!     assert_eq!(tokenizer, Tokenizer::from_name("o200k_base").unwrap());
//!     assert!(tokenizer.count_estimate("Hello, world!") > 0);
//! }
//! ```
//!
//! Grab a [`Tokenizer`] by name ([`Tokenizer::from_name`]) or by provider/checkpoint model ID
//! ([`Tokenizer::from_model`]), then call `count_estimate` (feature `estimate`, on by default)
//! or `encode` and `count_exact` (feature `exact`). Unknown names or models, and models whose
//! tokenizer is not compiled into the build, return an [`Error`]. [`Tokenizer::all`] lists
//! the tokenizers compiled in; each one is a Cargo feature of the same name.
//!
//! An estimate is one linear model per tokenizer over 26 character and run counts from a single
//! scan of the text: 26 `f32` weights, 104 bytes, and no lookup table. All float arithmetic is
//! f32 multiply then f32 add, left to right, without fused multiply-add, so results are
//! reproducible across platforms.
//!
//! Both counts take any [`Countable`]: a text, several texts, or [`Messages`] with the
//! [`Framing`] the caller chose. Each text is counted on its own and the counts are added.
//!
//! Exact encoding is available for the tokenizers whose vocabulary is public and bundled:
//! `cl100k_base` and `o200k_base`. For the others, [`Tokenizer::supports_exact`] is false.
//!
//! For a hosted model with single-message count labels, use `request_estimator`.
//!
//! This crate is a facade over `stopdividingbyfour-runtime`. The `pyo3` feature adds `stopdividingbyfour::pyo3`, the
//! Python classes of `stopdividingbyfour-pyo3`, and the `napi` feature adds `stopdividingbyfour::napi`, the JavaScript
//! classes of `stopdividingbyfour-napi`. All three follow the features enabled here, so one dependency line
//! picks the tokenizers, `estimate`/`exact` and the binding surface together.

#![cfg_attr(not(feature = "std"), no_std)]

pub use stopdividingbyfour_runtime::*;

/// PyO3 classes and functions for a host extension module.
#[cfg(feature = "pyo3")]
pub use stopdividingbyfour_pyo3 as pyo3;

/// napi-rs classes and functions for a host Node addon.
#[cfg(feature = "napi")]
pub use stopdividingbyfour_napi as napi;
