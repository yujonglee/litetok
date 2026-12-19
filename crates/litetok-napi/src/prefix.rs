use litetok_runtime::binding;
use napi::bindgen_prelude::BufferSlice;
use napi_derive::napi;

use crate::error::{count, js, prefix_slice};

/// A text estimate checkpoint for an append-only conversation. Made by `Tokenizer.prefix()`.
#[napi]
pub struct PrefixEstimate {
    inner: litetok_runtime::PrefixEstimate,
}

impl PrefixEstimate {
    /// The runtime checkpoint.
    pub fn inner(&self) -> &litetok_runtime::PrefixEstimate {
        &self.inner
    }

    /// Unwraps the runtime checkpoint.
    pub fn into_inner(self) -> litetok_runtime::PrefixEstimate {
        self.inner
    }
}

impl From<litetok_runtime::PrefixEstimate> for PrefixEstimate {
    fn from(inner: litetok_runtime::PrefixEstimate) -> Self {
        Self { inner }
    }
}

#[napi]
impl PrefixEstimate {
    /// Appends the exact next text, including any separators.
    #[napi]
    pub fn append(&mut self, suffix: &[u8]) -> napi::Result<()> {
        js(binding::append(&mut self.inner, suffix))
    }

    #[napi(skip_typescript)]
    pub fn append_len(&mut self, suffix: BufferSlice<'_>, len: u32) -> napi::Result<()> {
        let slice = prefix_slice(&suffix, len)?;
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
