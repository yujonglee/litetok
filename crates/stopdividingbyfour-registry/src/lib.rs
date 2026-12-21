//! Shared tokenizer identity. The `catalog` feature also reads pinned tokenizer sources and
//! locates the trained weights shipped beside them.
//!
//! This crate is an implementation detail. For the public Rust API, add
//! [`stopdividingbyfour`](https://docs.rs/stopdividingbyfour/) with `cargo add stopdividingbyfour`.

#![cfg_attr(not(any(feature = "std", test)), no_std)]

extern crate alloc;

mod boundary;
#[cfg(feature = "catalog")]
mod catalog;
mod error;
mod family;
mod id;
#[cfg(feature = "catalog")]
mod models;

pub use boundary::{EstimatorAssignment, ModelResolver};
#[cfg(feature = "catalog")]
pub use catalog::{Entry, Registry, Source, GENERATED, GENERATED_DIR, MANIFEST};
pub use error::{Error, Result};
pub use family::TokenizerFamily;
pub use id::{EstimatorId, ModelId, TokenizerId};
#[cfg(feature = "catalog")]
pub use models::{CatalogEntry, LabelSource, ModelCatalog};
