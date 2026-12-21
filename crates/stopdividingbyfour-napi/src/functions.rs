#[cfg(feature = "estimate")]
use napi::{Env, JsString};
use napi_derive::napi;
use stopdividingbyfour_runtime::binding;

#[cfg(feature = "estimate")]
use crate::error::{count, js, slice_bytes, with_js_str};

/// Estimated input tokens of one nonempty user message for a calibrated provider model.
#[cfg(feature = "estimate")]
#[napi(ts_args_type = "model: string, text: Uint8Array")]
pub fn estimate_single_user(
    env: Env,
    model: JsString<'_>,
    text: &[u8],
    len: Option<u32>,
) -> napi::Result<u32> {
    let slice = slice_bytes(text, len)?;
    with_js_str(env, model, |model| {
        js(binding::estimate_single_user(model, slice)).map(count)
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
