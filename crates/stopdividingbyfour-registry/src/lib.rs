//! Shared modality and tokenizer identity. The `catalog` feature also reads pinned tokenizer
//! sources, media formulas, and locates the trained weights shipped beside them.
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
mod framing;
mod id;
mod media;
#[cfg(feature = "wire")]
pub mod snapshot;
mod spec;
pub use spec::{Assignment, ModelSpec, RawFrame};
#[cfg(feature = "catalog")]
mod models;
#[cfg(feature = "catalog")]
pub mod sources;

#[doc(hidden)]
pub use boundary::prefix_matches;
pub use boundary::{
    Audio, EstimatorAssignment, Image, ModalityTarget, ModelRegistry, ModelResolver, Text, Video,
};
#[cfg(feature = "catalog")]
pub use catalog::{Entry, GeneratedFile, Registry, Source, COUNTS, GENERATED_DIR, MANIFEST};
pub use error::{Error, Result};
pub use family::{BuiltInEncoding, TokenizerFamily};
pub use framing::{Framing, GeminiFraming, GeminiRole, TargetFrame, ToolFraming, TrainedFrame};
pub use id::{AudioSpecId, EstimatorId, ImageSpecId, Modality, ModelId, TokenizerId, VideoSpecId};
#[cfg(feature = "catalog")]
pub use media::catalog::{
    AudioCatalog, AudioCatalogEntry, ImageCatalog, ImageCatalogEntry, VideoCatalog,
    VideoCatalogEntry,
};
pub use media::{AudioFormula, ImageFormula, PatchLimits, SmallSide, VideoFormula};
#[cfg(feature = "catalog")]
pub use models::{
    CatalogEntry, CountApi, CountSupport, EstimatorPolicy, LabelSource, ModelCatalog, ResolvedText,
    Scope,
};

/// Hosted counting APIs. The v1 snapshot has its own closed set of providers.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[cfg_attr(
    feature = "wire",
    derive(serde::Deserialize, serde::Serialize),
    serde(rename_all = "lowercase")
)]
pub enum CountProvider {
    Anthropic,
    Gemini,
    Mistral,
    OpenAi,
}
