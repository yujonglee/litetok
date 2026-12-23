//! Text feature extraction and scoring shared by inference and training. The runtime also uses
//! analytical media token counters and optional image dimension and audio duration readers.
//!
//! This crate is an implementation detail. For the public Rust API, add
//! [`stopdividingbyfour`](https://docs.rs/stopdividingbyfour/) with `cargo add stopdividingbyfour`.

#![cfg_attr(not(any(feature = "std", test)), no_std)]

#[cfg(feature = "sniff")]
mod audio;
mod error;
mod features;
mod media;
mod prefix;
mod single_user;
#[cfg(feature = "sniff")]
pub mod sniff;
mod spec;
mod text;

#[cfg(feature = "sniff")]
pub use audio::AudioFormat;
pub use error::EstimateError;
pub use features::{features, FEATURE_COUNT, FEATURE_NAMES};
pub use media::{
    count_audio_formula, count_image_formula, count_video_formula, AudioInput, AudioSpec,
    ImageDetail, ImageInput, ImageSpec, MediaError, ParseImageDetailError,
    ParseVideoResolutionError, VideoInput, VideoResolution, VideoSpec,
};
pub use prefix::PrefixEstimate;
pub use single_user::{JointEstimate, SingleUserEstimator};
#[cfg(feature = "sniff")]
pub use sniff::{
    image_dimensions, sniff_step, ImageDimensions, ImageFormat, SniffError, SniffStep, SNIFF_WINDOW,
};
pub use spec::{LinearV1Weights, Spec};
