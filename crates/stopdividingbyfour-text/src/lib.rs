//! Text scanning helpers with no notion of tokens or models.
//!
//! This crate is an implementation detail of
//! [`stopdividingbyfour`](https://docs.rs/stopdividingbyfour/).

#![cfg_attr(not(test), no_std)]

pub mod pairs;
pub mod runs;
mod script;
mod utf8;

pub use script::{script, Script};
pub use utf8::{decode_3byte, decode_non_ascii};
