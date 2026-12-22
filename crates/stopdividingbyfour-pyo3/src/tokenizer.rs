use pyo3::prelude::*;

use stopdividingbyfour_runtime::binding;

use crate::error::Result;
#[cfg(feature = "estimate")]
use crate::prefix::PrefixEstimate;

/// A supported text tokenizer, looked up by registry name such as "o200k_base".
#[pyclass(frozen, eq, hash, from_py_object)]
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct TextTokenizer {
    inner: stopdividingbyfour_runtime::TextTokenizer,
}

impl TextTokenizer {
    /// The runtime text tokenizer.
    pub fn inner(&self) -> stopdividingbyfour_runtime::TextTokenizer {
        self.inner
    }
}

impl From<stopdividingbyfour_runtime::TextTokenizer> for TextTokenizer {
    fn from(inner: stopdividingbyfour_runtime::TextTokenizer) -> Self {
        Self { inner }
    }
}

#[pymethods]
impl TextTokenizer {
    /// Looks up a text tokenizer by its registry name.
    #[new]
    fn new(name: &str) -> Result<Self> {
        Ok(stopdividingbyfour_runtime::TextTokenizer::from_name(name)?.into())
    }

    /// Looks up a text tokenizer by its registry name. Same as TextTokenizer(name).
    #[staticmethod]
    fn from_name(name: &str) -> Result<Self> {
        Self::new(name)
    }

    /// Looks up a text tokenizer by provider or checkpoint model ID.
    #[staticmethod]
    fn from_model(model: &str) -> Result<Self> {
        Ok(stopdividingbyfour_runtime::TextTokenizer::from_model(model)?.into())
    }

    /// The registry name.
    #[getter]
    fn name(&self) -> &'static str {
        self.inner.name()
    }

    /// The tokenizer's segmentation algorithm.
    #[getter]
    fn family(&self) -> &'static str {
        self.inner.family().as_str()
    }

    /// Whether encode and count_exact work for this tokenizer.
    #[cfg(feature = "exact")]
    #[getter]
    fn supports_exact(&self) -> bool {
        self.inner.supports_exact()
    }

    /// Estimated token count for text, without special tokens.
    #[cfg(feature = "estimate")]
    fn count_estimate(&self, text: &str) -> Result<usize> {
        Ok(binding::count_estimate(self.inner, text)?)
    }

    /// Starts an empty append-only text estimate for this tokenizer.
    #[cfg(feature = "estimate")]
    fn prefix(&self) -> PrefixEstimate {
        PrefixEstimate::from(self.inner.prefix())
    }

    /// Token IDs for text. Special-token strings are encoded as plain text.
    #[cfg(feature = "exact")]
    fn encode(&self, py: Python<'_>, text: &str) -> Result<Vec<u32>> {
        Ok(py.detach(|| self.inner.encode(text))?)
    }

    /// Exact token count for text: the length of encode(text).
    #[cfg(feature = "exact")]
    fn count_exact(&self, py: Python<'_>, text: &str) -> Result<usize> {
        Ok(py.detach(|| self.inner.count_exact(text))?)
    }

    fn __repr__(&self) -> String {
        binding::repr(self.inner)
    }
}
