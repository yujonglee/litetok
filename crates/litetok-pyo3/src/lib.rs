//! PyO3 classes and functions for litetok, for any extension module to register.
//!
//! Reach this crate as `litetok::pyo3` through the `litetok` crate's `pyo3` feature. Every
//! `#[cfg]` that depends on `estimate` or `exact` is in this crate, never in a macro expansion,
//! so the Python surface always matches the runtime the host compiled, whatever features
//! the host crate has itself.
//!
//! Three ways in, from most to least packaged:
//!
//! ```ignore
//! // 1. A whole extension module, as the `litetok` Python package is. The host needs `pyo3` as a dependency.
//! litetok::pyo3::pymodule!(fn _litetok, module = "litetok");
//!
//! // 2. A submodule of an existing extension module, such as `mypkg._rust.litetok`.
//! m.add_submodule(&litetok::pyo3::submodule(m.py(), "mypkg._rust.litetok")?)?;
//!
//! // 3. Everything added straight into an existing module.
//! litetok::pyo3::register(m)?;
//! ```
//!
//! [`Tokenizer`] and [`PrefixEstimate`] are also plain Rust types, so a host's own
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
