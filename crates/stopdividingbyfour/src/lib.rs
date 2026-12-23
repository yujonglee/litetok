//! Multimodal token counts selected by model ID or modality spec: fast text estimates, exact
//! text encoding, image, audio and video estimates, and zero-dep readers for image dimensions
//! and audio durations.
//!
//! ```
//! use stopdividingbyfour::{ImageDetail, ImageInput, Model, TextTokenizer};
//! # #[cfg(feature = "estimate")]
//! if let Ok(model) = Model::from_id("gpt-4o") {
//!     assert_eq!(model.text().unwrap(), TextTokenizer::from_name("o200k_base").unwrap());
//!     let image = ImageInput::new(1024, 1024).unwrap().with_detail(ImageDetail::High);
//!     assert_eq!(model.count_image(image).unwrap(), 765);
//! }
//! ```
//!
//! This crate is a facade over `stopdividingbyfour-runtime`. The `pyo3` feature adds
//! `stopdividingbyfour::pyo3`, and the `napi` feature adds `stopdividingbyfour::napi`.

#![cfg_attr(not(feature = "std"), no_std)]

pub use stopdividingbyfour_runtime::*;

/// Estimates for OpenAI, Anthropic and Gemini request bodies.
#[cfg(feature = "providers")]
pub use stopdividingbyfour_providers as providers;

/// PyO3 classes and functions for a host extension module.
#[cfg(feature = "pyo3")]
pub use stopdividingbyfour_pyo3 as pyo3;

/// napi-rs classes and functions for a host Node addon.
#[cfg(feature = "napi")]
pub use stopdividingbyfour_napi as napi;
