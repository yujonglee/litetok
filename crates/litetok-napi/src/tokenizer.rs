use litetok_runtime::binding;
#[cfg(feature = "estimate")]
use napi::bindgen_prelude::BufferSlice;
use napi::{Env, JsString};
use napi_derive::napi;

#[cfg(any(feature = "estimate", feature = "exact"))]
use crate::error::count;
#[cfg(feature = "estimate")]
use crate::error::prefix_slice;
use crate::error::{js, with_js_str};
#[cfg(feature = "estimate")]
use crate::prefix::PrefixEstimate;

/// A supported tokenizer, looked up by registry name such as "o200k_base".
#[napi]
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct Tokenizer {
    inner: litetok_runtime::Tokenizer,
}

impl Tokenizer {
    /// The runtime tokenizer.
    pub fn inner(&self) -> litetok_runtime::Tokenizer {
        self.inner
    }
}

impl From<litetok_runtime::Tokenizer> for Tokenizer {
    fn from(inner: litetok_runtime::Tokenizer) -> Self {
        Self { inner }
    }
}

#[napi]
impl Tokenizer {
    /// Looks up a tokenizer by its registry name.
    #[napi(constructor)]
    pub fn new(env: Env, name: JsString<'_>) -> napi::Result<Self> {
        with_js_str(env, name, |name| {
            js(litetok_runtime::Tokenizer::from_name(name)).map(Self::from)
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
    #[napi]
    pub fn count_estimate(&self, text: &[u8]) -> napi::Result<u32> {
        js(binding::count_estimate(self.inner, text)).map(count)
    }

    #[napi(skip_typescript)]
    pub fn count_estimate_len(&self, text: BufferSlice<'_>, len: u32) -> napi::Result<u32> {
        let slice = prefix_slice(&text, len)?;
        js(binding::count_estimate(self.inner, slice)).map(count)
    }

    #[napi(skip_typescript)]
    pub fn estimate_single_user_len(
        env: Env,
        model: JsString<'_>,
        text: BufferSlice<'_>,
        len: u32,
    ) -> napi::Result<u32> {
        let slice = prefix_slice(&text, len)?;
        with_js_str(env, model, |model| {
            js(binding::estimate_single_user(model, slice)).map(count)
        })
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
