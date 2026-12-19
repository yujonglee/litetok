use litetok_runtime::binding;
#[cfg(feature = "estimate")]
use napi::{Env, JsString};
use napi_derive::napi;

#[cfg(feature = "estimate")]
use crate::error::{count, js, with_js_str};

/// Estimated input tokens of one nonempty user message for a calibrated provider model.
#[cfg(feature = "estimate")]
#[napi]
pub fn estimate_single_user(env: Env, model: JsString<'_>, text: &[u8]) -> napi::Result<u32> {
    with_js_str(env, model, |model| {
        js(binding::estimate_single_user(model, text)).map(count)
    })
}

/// Provider model IDs with single-user-message estimates.
#[cfg(feature = "estimate")]
#[napi]
pub fn request_models() -> Vec<&'static str> {
    binding::request_models()
}

/// Names of every compiled-in tokenizer, sorted.
#[napi]
pub fn tokenizers() -> Vec<&'static str> {
    binding::tokenizers()
}
