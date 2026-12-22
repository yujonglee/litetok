use napi_derive::napi;
use stopdividingbyfour_runtime::binding;

use crate::error::{count, js, slice_bytes};

/// A text estimate checkpoint for an append-only conversation. Made by `TextTokenizer.prefix()`.
#[napi]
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

#[napi]
impl PrefixEstimate {
    /// Appends the exact next text, including any separators.
    #[napi(ts_args_type = "suffix: Uint8Array")]
    pub fn append(&mut self, suffix: &[u8], len: Option<u32>) -> napi::Result<()> {
        let slice = slice_bytes(suffix, len)?;
        js(binding::append(&mut self.inner, slice))
    }

    /// Estimated token count for all text appended so far.
    #[napi]
    pub fn estimate(&self) -> u32 {
        count(self.inner.estimate())
    }

    /// Branches from this prefix without changing the original.
    #[napi]
    pub fn fork(&self) -> Self {
        Self {
            inner: self.inner.clone(),
        }
    }
}
