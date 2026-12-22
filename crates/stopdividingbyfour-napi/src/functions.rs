#[cfg(feature = "estimate")]
use napi::{Env, JsString};
use napi_derive::napi;
use stopdividingbyfour_runtime::binding;

#[cfg(any(feature = "estimate", feature = "sniff"))]
use crate::error::js;
#[cfg(feature = "estimate")]
use crate::error::{count, slice_bytes, with_js_str};
#[cfg(feature = "sniff")]
use crate::media::ImageDimensions;

/// Text as UTF-8 bytes. Only text parameters use this name, so a wrapper that encodes strings can
/// tell them from binary data, which stays `Uint8Array`.
#[cfg(any(feature = "estimate", feature = "exact"))]
#[napi]
#[expect(dead_code, reason = "only the generated declarations use it")]
pub type Utf8Text = napi::bindgen_prelude::Uint8Array;

/// Estimated input tokens of one nonempty user message for a provider model in `requestModels()`.
#[cfg(feature = "estimate")]
#[napi(ts_args_type = "model: string, text: Utf8Text")]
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

/// Names of every compiled-in text tokenizer, sorted.
#[napi]
pub fn tokenizers() -> Vec<&'static str> {
    binding::tokenizers()
}

/// Names of every compiled-in image spec, sorted.
#[napi]
pub fn image_specs() -> Vec<&'static str> {
    binding::image_specs()
}

/// Names of every compiled-in audio spec, sorted.
#[napi]
pub fn audio_specs() -> Vec<&'static str> {
    binding::audio_specs()
}

/// Sniffs dimensions and format from PNG, JPEG, WebP, or GIF header bytes.
#[cfg(feature = "sniff")]
#[napi]
pub fn image_dimensions(bytes: &[u8]) -> napi::Result<ImageDimensions> {
    js(binding::image_dimensions(bytes)).map(|dims| ImageDimensions {
        width: dims.width.get(),
        height: dims.height.get(),
        format: dims.format.as_str().to_string(),
    })
}
