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

/// A supported text tokenizer, looked up by registry name such as "o200k_base".
#[napi]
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

#[napi]
impl TextTokenizer {
    /// Looks up a text tokenizer by its registry name.
    #[napi(constructor)]
    pub fn new(env: Env, name: JsString<'_>) -> napi::Result<Self> {
        with_js_str(env, name, |name| {
            js(stopdividingbyfour_runtime::TextTokenizer::from_name(name)).map(Self::from)
        })
    }

    /// Looks up a text tokenizer by its registry name. Same as new TextTokenizer(name).
    #[napi(factory)]
    pub fn from_name(env: Env, name: JsString<'_>) -> napi::Result<Self> {
        Self::new(env, name)
    }

    /// Looks up a text tokenizer by provider or checkpoint model ID.
    #[napi(factory)]
    pub fn from_model(env: Env, model: JsString<'_>) -> napi::Result<Self> {
        with_js_str(env, model, |model| {
            js(stopdividingbyfour_runtime::TextTokenizer::from_model(model)).map(Self::from)
        })
    }

    /// The registry name.
    #[napi(getter)]
    pub fn name(&self) -> &'static str {
        self.inner.name()
    }

    /// The tokenizer's segmentation algorithm.
    #[napi(
        getter,
        ts_return_type = "'bpe' | 'wordpiece' | 'unigram' | 'wordlevel' | 'unknown'"
    )]
    pub fn family(&self) -> &'static str {
        self.inner.family().as_str()
    }

    /// `TextTokenizer("o200k_base")`, for `String(tokenizer)` and template literals.
    #[allow(clippy::inherent_to_string)]
    #[napi]
    pub fn to_string(&self) -> String {
        binding::repr(self.inner)
    }
}

#[cfg(feature = "estimate")]
#[napi]
impl TextTokenizer {
    /// Estimated token count for text, without special tokens.
    #[napi(ts_args_type = "text: Utf8Text")]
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
impl TextTokenizer {
    /// Whether encode and countExact work for this tokenizer.
    #[napi(getter)]
    pub fn supports_exact(&self) -> bool {
        self.inner.supports_exact()
    }

    /// Token IDs for text. Special-token strings are encoded as plain text.
    #[napi(ts_args_type = "text: Utf8Text")]
    pub fn encode(&self, text: &[u8]) -> napi::Result<napi::bindgen_prelude::Uint32Array> {
        js(binding::encode(self.inner, text)).map(Into::into)
    }

    /// Exact token count for text: the length of encode(text).
    #[napi(ts_args_type = "text: Utf8Text")]
    pub fn count_exact(&self, text: &[u8]) -> napi::Result<u32> {
        js(binding::count_exact(self.inner, text)).map(count)
    }
}
