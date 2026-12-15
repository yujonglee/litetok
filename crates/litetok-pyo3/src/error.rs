use litetok_runtime::binding;
use pyo3::exceptions::PyValueError;
use pyo3::PyErr;

/// A result that fails with [`Error`].
pub type Result<T, E = Error> = std::result::Result<T, E>;

/// Every error the Python API raises, as a `ValueError`. The cases and messages are
/// [`litetok_runtime::binding::Error`], shared with the other bindings.
#[derive(Debug, thiserror::Error)]
#[error(transparent)]
pub struct Error(#[from] pub binding::Error);

impl From<litetok_runtime::Error> for Error {
    fn from(error: litetok_runtime::Error) -> Self {
        Self(error.into())
    }
}

impl From<Error> for PyErr {
    fn from(error: Error) -> Self {
        PyValueError::new_err(error.to_string())
    }
}
