//! Model and per-modality token counting (text, image, audio, video), exact encoding, and embedded
//! registry data.
//!
//! This crate is an implementation detail. For the public Rust API, add
//! [`stopdividingbyfour`](https://docs.rs/stopdividingbyfour/) with `cargo add stopdividingbyfour`.

#![cfg_attr(not(any(feature = "std", test)), no_std)]

extern crate alloc;

pub use stopdividingbyfour_core::{
    count_audio_formula, count_image_formula, count_video_formula, AudioInput, AudioSpec,
    ImageDetail, ImageInput, ImageSpec, MediaError, ParseImageDetailError, VideoInput,
    VideoResolution, VideoSpec,
};
#[cfg(feature = "sniff")]
pub use stopdividingbyfour_core::{
    image_dimensions, sniff_step, AudioFormat, ImageDimensions, ImageFormat, SniffError, SniffStep,
    SNIFF_WINDOW,
};
#[cfg(feature = "estimate")]
pub use stopdividingbyfour_core::{EstimateError, JointEstimate, SingleUserEstimator};
pub use stopdividingbyfour_registry::{
    Assignment, Audio, AudioFormula, AudioSpecId, CountProvider, EstimatorAssignment, EstimatorId,
    Framing, GeminiFraming, GeminiRole, Image, ImageFormula, ImageSpecId, Modality, ModelId,
    ModelRegistry, ModelResolver, ModelSpec, PatchLimits, RawFrame, SmallSide, TargetFrame, Text,
    TokenizerFamily, TokenizerId, ToolFraming, TrainedFrame, Video, VideoFormula, VideoSpecId,
};

// Compatibility for callers of the original low-level estimator API.
#[cfg(feature = "estimate")]
#[doc(hidden)]
pub use stopdividingbyfour_core::{features, LinearV1Weights, Spec, FEATURE_COUNT};

pub mod binding;
mod catalog;
mod countable;
#[cfg(feature = "estimate")]
mod custom;
mod error;
#[cfg(feature = "estimate")]
mod estimate;
#[cfg(feature = "exact")]
mod exact;
mod media;
mod model_handle;
#[cfg(feature = "estimate")]
mod request;
#[cfg(feature = "snapshot")]
pub mod snapshot;
mod tokenizer;

mod model {
    include!(concat!(env!("OUT_DIR"), "/model.rs"));
}

pub use catalog::BundledCatalog;
#[cfg(feature = "exact")]
pub use countable::Exact;
pub use countable::{
    ContentPart, Countable, Flattened, FramedItems, Item, Message, Messages, Request, RequestFrame,
    TokenCounter, ToolChoice,
};
#[cfg(feature = "estimate")]
pub use custom::{CustomModel, CustomModelError};
pub use error::{Error, Result};
#[cfg(feature = "estimate")]
pub use estimate::{
    estimate_text, fallback_text_estimator, text_estimator, text_estimator_for_spec, TextEstimate,
    TextFallback,
};
pub use media::{AudioCounter, ImageCounter, VideoCounter};
pub use model_handle::{Model, ResolveError, TokenBreakdown};
#[cfg(feature = "estimate")]
pub use request::{
    gemini_framing, request_estimator, request_estimators, request_model, request_models,
    RequestEstimate, RequestModel,
};
#[cfg(feature = "estimate")]
pub use tokenizer::PrefixEstimate;
pub use tokenizer::TextTokenizer;
