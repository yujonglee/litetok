//! PyO3 classes and functions for stopdividingbyfour, for any extension module to register.
//!
//! This crate is an implementation detail. Run `cargo add stopdividingbyfour --features pyo3`
//! to use [`stopdividingbyfour::pyo3`](https://docs.rs/stopdividingbyfour/latest/stopdividingbyfour/#reexport.pyo3).
//!
//! Every `#[cfg]` that depends on `estimate` or `exact` is in this crate,
//! never in a macro expansion, so the Python surface always matches the runtime
//! the host compiled, whatever features the host crate has itself.
//!
//! Three ways in, from most to least packaged:
//!
//! ```ignore
//! // 1. A whole extension module, as the `stopdividingbyfour` Python package is. The host needs `pyo3` as a dependency.
//! stopdividingbyfour::pyo3::pymodule!(fn _stopdividingbyfour, module = "stopdividingbyfour");
//!
//! // 2. A submodule of an existing extension module, such as `mypkg._rust.stopdividingbyfour`.
//! m.add_submodule(&stopdividingbyfour::pyo3::submodule(m.py(), "mypkg._rust.stopdividingbyfour")?)?;
//!
//! // 3. Everything added straight into an existing module.
//! stopdividingbyfour::pyo3::register(m)?;
//! ```
//!
//! [`Tokenizer`] and `PrefixEstimate` (with the `estimate` feature) are plain Rust types, so a host's
//! `#[pyfunction]`s can accept or return them and reach the runtime value with `inner()`.

mod error;
mod functions;
mod macros;
mod module;
#[cfg(feature = "estimate")]
mod prefix;
mod tokenizer;

/// The PyO3 this crate was built against. A host must link the same one.
pub use pyo3;

pub use error::{Error, Result};
pub use functions::tokenizers;
#[cfg(feature = "estimate")]
pub use functions::{estimate_single_user, request_models};
pub use module::{register, register_as, submodule};
#[cfg(feature = "estimate")]
pub use prefix::PrefixEstimate;
pub use tokenizer::Tokenizer;
