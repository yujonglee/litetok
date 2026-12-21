use napi::{Env, JsString};
use napi_derive::napi;
use stopdividingbyfour_runtime::binding;

#[cfg(any(feature = "estimate", feature = "exact"))]
use crate::error::count;
#[cfg(feature = "estimate")]
use crate::error::slice_bytes;
use crate::error::{js, with_js_str};
#[cfg(feature = "estimate")]
use crate::prefix::PrefixEstimate;

/// A supported tokenizer, looked up by registry name such as "o200k_base".
#[napi]
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct Tokenizer {
    inner: stopdividingbyfour_runtime::Tokenizer,
}

impl Tokenizer {
    /// The runtime tokenizer.
    pub fn inner(&self) -> stopdividingbyfour_runtime::Tokenizer {
        self.inner
    }
}

impl From<stopdividingbyfour_runtime::Tokenizer> for Tokenizer {
    fn from(inner: stopdividingbyfour_runtime::Tokenizer) -> Self {
        Self { inner }
    }
}

#[napi]
impl Tokenizer {
    /// Looks up a tokenizer by its registry name.
    #[napi(constructor)]
    pub fn new(env: Env, name: JsString<'_>) -> napi::Result<Self> {
        with_js_str(env, name, |name| {
            js(stopdividingbyfour_runtime::Tokenizer::from_name(name)).map(Self::from)
        })
    }

    /// Looks up a tokenizer by its registry name. Same as new Tokenizer(name).
    #[napi(factory)]
    pub fn from_name(env: Env, name: JsString<'_>) -> napi::Result<Self> {
        Self::new(env, name)
    }

    /// The registry name.
    #[napi(getter)]
    pub fn name(&self) -> &'static str {
        self.inner.name()
    }

    /// The tokenizer's segmentation algorithm.
    #[napi(
        getter,
        ts_return_type = "'bpe' | 'wordpiece' | 'unigram' | 'wordlevel'"
    )]
    pub fn family(&self) -> &'static str {
        self.inner.family().as_str()
    }

    /// `Tokenizer("o200k_base")`, for `String(tokenizer)` and template literals.
    #[allow(clippy::inherent_to_string)]
    #[napi]
    pub fn to_string(&self) -> String {
        binding::repr(self.inner)
    }
}

#[cfg(feature = "estimate")]
#[napi]
impl Tokenizer {
    /// Estimated token count for text, without special tokens.
    #[napi(ts_args_type = "text: Uint8Array")]
    pub fn count_estimate(&self, text: &[u8], len: Option<u32>) -> napi::Result<u32> {
        let slice = slice_bytes(text, len)?;
        js(binding::count_estimate(self.inner, slice)).map(count)
    }

    /// Starts an empty append-only text estimate for this tokenizer.
    #[napi]
    pub fn prefix(&self) -> PrefixEstimate {
        PrefixEstimate::from(self.inner.prefix())
    }
}

#[cfg(feature = "exact")]
#[napi]
impl Tokenizer {
    /// Whether encode and countExact work for this tokenizer.
    #[napi(getter)]
    pub fn supports_exact(&self) -> bool {
        self.inner.supports_exact()
    }

    /// Token IDs for text. Special-token strings are encoded as plain text.
    #[napi]
    pub fn encode(&self, text: &[u8]) -> napi::Result<napi::bindgen_prelude::Uint32Array> {
        js(binding::encode(self.inner, text)).map(Into::into)
    }

    /// Exact token count for text: the length of encode(text).
    #[napi]
    pub fn count_exact(&self, text: &[u8]) -> napi::Result<u32> {
        js(binding::count_exact(self.inner, text)).map(count)
    }
}
