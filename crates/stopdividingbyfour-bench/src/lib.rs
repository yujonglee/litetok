//! Shared measurement loop for native token counters.

#[cfg(feature = "stopdividingbyfour")]
pub mod engines;
mod error;
pub mod fixtures;
mod runner;
mod workload;

pub use error::{Error, Result};
pub use fixtures::synthetic;
pub use runner::{model_path, run, Counter};
