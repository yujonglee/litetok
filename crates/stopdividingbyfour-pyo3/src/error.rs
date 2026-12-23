use pyo3::exceptions::PyValueError;
use pyo3::PyErr;
use stopdividingbyfour_runtime::binding;

/// A result that fails with [`Error`].
pub type Result<T, E = Error> = std::result::Result<T, E>;

/// These errors convert to Python `ValueError`. `Registry.fetch` raises `RuntimeError` for a
/// failed download and `TypeError` for an incompatible HTTP client response.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum Error {
    /// A checked runtime operation failed.
    #[error(transparent)]
    Binding(#[from] binding::Error),
    /// A provider body has no estimate.
    #[cfg(feature = "providers")]
    #[error(transparent)]
    Provider(#[from] stopdividingbyfour_providers::Error),
}

impl From<stopdividingbyfour_runtime::Error> for Error {
    fn from(error: stopdividingbyfour_runtime::Error) -> Self {
        Self::Binding(error.into())
    }
}

impl From<Error> for PyErr {
    fn from(error: Error) -> Self {
        PyValueError::new_err(error.to_string())
    }
}
