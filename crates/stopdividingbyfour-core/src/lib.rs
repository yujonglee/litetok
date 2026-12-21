//! Feature extraction and token-count estimation shared by inference and training.
//!
//! This crate is an implementation detail. For the public Rust API, add
//! [`stopdividingbyfour`](https://docs.rs/stopdividingbyfour/) with `cargo add stopdividingbyfour`.

#![cfg_attr(not(any(feature = "std", test)), no_std)]

mod error;
mod features;
mod prefix;
mod single_user;
mod spec;

pub use error::EstimateError;
pub use features::{features, FEATURE_COUNT, FEATURE_NAMES};
pub use prefix::PrefixEstimate;
pub use single_user::SingleUserEstimator;
pub use spec::Spec;
