//! Tokenizer lookup, token count estimation, exact encoding and embedded model data.
//!
//! This crate is an implementation detail. For the public Rust API, add
//! [`stopdividingbyfour`](https://docs.rs/stopdividingbyfour/) with `cargo add stopdividingbyfour`.

#![cfg_attr(not(any(feature = "std", test)), no_std)]

extern crate alloc;

#[cfg(feature = "estimate")]
pub use stopdividingbyfour_core::{EstimateError, SingleUserEstimator};
pub use stopdividingbyfour_registry::{
    EstimatorAssignment, EstimatorId, ModelId, ModelResolver, TokenizerFamily, TokenizerId,
};

// Compatibility for callers of the original low-level estimator API.
#[cfg(feature = "estimate")]
#[doc(hidden)]
pub use stopdividingbyfour_core::{features, Spec, FEATURE_COUNT};

pub mod binding;
mod catalog;
mod countable;
mod error;
#[cfg(feature = "exact")]
mod exact;
#[cfg(feature = "estimate")]
mod request;
mod tokenizer;

mod model {
    include!(concat!(env!("OUT_DIR"), "/model.rs"));
}

pub use catalog::BundledCatalog;
#[cfg(feature = "exact")]
pub use countable::Exact;
pub use countable::{Countable, Framing, Message, Messages, TokenCounter};
pub use error::{Error, Result};
#[cfg(feature = "estimate")]
pub use request::{request_estimator, request_estimators};
#[cfg(feature = "estimate")]
pub use tokenizer::PrefixEstimate;
pub use tokenizer::Tokenizer;
