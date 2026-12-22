use pyo3::prelude::*;

use stopdividingbyfour_runtime::binding;

use crate::error::Result;

/// A text estimate checkpoint for an append-only conversation. Made by `TextTokenizer.prefix()`.
// Not Clone: pyo3 0.29 and 0.30 disagree on how a Clone pyclass opts out of FromPyObject.
#[pyclass]
pub struct PrefixEstimate {
    inner: stopdividingbyfour_runtime::PrefixEstimate,
}

impl PrefixEstimate {
    /// The runtime checkpoint.
    pub fn inner(&self) -> &stopdividingbyfour_runtime::PrefixEstimate {
        &self.inner
    }

    /// Unwraps the runtime checkpoint.
    pub fn into_inner(self) -> stopdividingbyfour_runtime::PrefixEstimate {
        self.inner
    }
}

impl From<stopdividingbyfour_runtime::PrefixEstimate> for PrefixEstimate {
    fn from(inner: stopdividingbyfour_runtime::PrefixEstimate) -> Self {
        Self { inner }
    }
}

#[pymethods]
impl PrefixEstimate {
    /// Appends the exact next text, including any separators.
    fn append(&mut self, suffix: &str) -> Result<()> {
        Ok(binding::append(&mut self.inner, suffix)?)
    }

    /// Estimated token count for all text appended so far.
    fn estimate(&self) -> usize {
        self.inner.estimate()
    }

    /// Branches from this prefix without changing the original.
    fn fork(&self) -> Self {
        Self {
            inner: self.inner.clone(),
        }
    }
}
