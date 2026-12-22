use napi::{Env, JsString};
use napi_derive::napi;
use stopdividingbyfour_runtime::{binding, ImageDetail};

use crate::error::{count, js, with_js_str};
use crate::tokenizer::TextTokenizer;

fn parse_detail(detail: Option<String>) -> napi::Result<ImageDetail> {
    match detail {
        None => Ok(ImageDetail::Auto),
        Some(s) => js(binding::parse_image_detail(&s)),
    }
}

/// Dimensions and format sniffed from an image header.
#[cfg(feature = "sniff")]
#[napi(object)]
pub struct ImageDimensions {
    pub width: u32,
    pub height: u32,
    pub format: String,
}

/// A supported image token counter, looked up by spec name or model ID.
#[napi]
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct ImageCounter {
    inner: stopdividingbyfour_runtime::ImageCounter,
}

impl ImageCounter {
    pub fn inner(&self) -> stopdividingbyfour_runtime::ImageCounter {
        self.inner
    }
}

impl From<stopdividingbyfour_runtime::ImageCounter> for ImageCounter {
    fn from(inner: stopdividingbyfour_runtime::ImageCounter) -> Self {
        Self { inner }
    }
}

#[napi]
impl ImageCounter {
    #[napi(constructor)]
    pub fn new(env: Env, name: JsString<'_>) -> napi::Result<Self> {
        with_js_str(env, name, |name| {
            js(stopdividingbyfour_runtime::ImageCounter::from_name(name)).map(Self::from)
        })
    }

    #[napi(factory)]
    pub fn from_name(env: Env, name: JsString<'_>) -> napi::Result<Self> {
        Self::new(env, name)
    }

    #[napi(factory)]
    pub fn from_model(env: Env, model: JsString<'_>) -> napi::Result<Self> {
        with_js_str(env, model, |model| {
            js(stopdividingbyfour_runtime::ImageCounter::from_model(model)).map(Self::from)
        })
    }

    #[napi(getter)]
    pub fn name(&self) -> &'static str {
        self.inner.name()
    }

    #[napi]
    pub fn count(&self, width: u32, height: u32, detail: Option<String>) -> napi::Result<u32> {
        let detail = parse_detail(detail)?;
        js(binding::count_image(self.inner, width, height, detail)).map(count)
    }
}

#[cfg(feature = "sniff")]
#[napi]
impl ImageCounter {
    #[napi]
    pub fn count_bytes(&self, bytes: &[u8], detail: Option<String>) -> napi::Result<u32> {
        let detail = parse_detail(detail)?;
        js(self.inner.count_bytes(bytes, detail)).map(count)
    }
}

/// A supported audio token counter, looked up by spec name or model ID.
#[napi]
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct AudioCounter {
    inner: stopdividingbyfour_runtime::AudioCounter,
}

impl AudioCounter {
    pub fn inner(&self) -> stopdividingbyfour_runtime::AudioCounter {
        self.inner
    }
}

impl From<stopdividingbyfour_runtime::AudioCounter> for AudioCounter {
    fn from(inner: stopdividingbyfour_runtime::AudioCounter) -> Self {
        Self { inner }
    }
}

#[napi]
impl AudioCounter {
    #[napi(constructor)]
    pub fn new(env: Env, name: JsString<'_>) -> napi::Result<Self> {
        with_js_str(env, name, |name| {
            js(stopdividingbyfour_runtime::AudioCounter::from_name(name)).map(Self::from)
        })
    }

    #[napi(factory)]
    pub fn from_name(env: Env, name: JsString<'_>) -> napi::Result<Self> {
        Self::new(env, name)
    }

    #[napi(factory)]
    pub fn from_model(env: Env, model: JsString<'_>) -> napi::Result<Self> {
        with_js_str(env, model, |model| {
            js(stopdividingbyfour_runtime::AudioCounter::from_model(model)).map(Self::from)
        })
    }

    #[napi(getter)]
    pub fn name(&self) -> &'static str {
        self.inner.name()
    }

    #[napi]
    pub fn count(&self, duration_ms: f64) -> napi::Result<u32> {
        if !duration_ms.is_finite() || duration_ms < 0.0 || duration_ms > u64::MAX as f64 {
            return Err(napi::Error::new(
                napi::Status::InvalidArg,
                "durationMs must be a non-negative finite integer",
            ));
        }
        Ok(count(binding::count_audio(self.inner, duration_ms as u64)))
    }
}

/// A resolved multimodal model handle.
#[napi]
pub struct Model {
    inner: stopdividingbyfour_runtime::Model,
}

impl Model {
    pub fn inner(&self) -> &stopdividingbyfour_runtime::Model {
        &self.inner
    }
}

#[napi]
impl Model {
    #[napi(constructor)]
    pub fn new(env: Env, id: JsString<'_>) -> napi::Result<Self> {
        with_js_str(env, id, |id| {
            js(stopdividingbyfour_runtime::Model::from_id(id)).map(|inner| Self { inner })
        })
    }

    #[napi(factory)]
    pub fn from_id(env: Env, id: JsString<'_>) -> napi::Result<Self> {
        Self::new(env, id)
    }

    #[napi(getter)]
    pub fn id(&self) -> &str {
        self.inner.id()
    }

    #[napi(getter)]
    pub fn text(&self) -> Option<TextTokenizer> {
        self.inner.text().map(TextTokenizer::from)
    }

    #[napi(getter)]
    pub fn image(&self) -> Option<ImageCounter> {
        self.inner.image().map(ImageCounter::from)
    }

    #[napi(getter)]
    pub fn audio(&self) -> Option<AudioCounter> {
        self.inner.audio().map(AudioCounter::from)
    }

    #[napi]
    pub fn count_image(
        &self,
        width: u32,
        height: u32,
        detail: Option<String>,
    ) -> napi::Result<u32> {
        let detail = parse_detail(detail)?;
        js(self
            .inner
            .count_image(stopdividingbyfour_runtime::ImageInput {
                width,
                height,
                detail,
            }))
        .map(count)
    }

    #[napi]
    pub fn count_audio(&self, duration_ms: f64) -> napi::Result<u32> {
        if !duration_ms.is_finite() || duration_ms < 0.0 || duration_ms > u64::MAX as f64 {
            return Err(napi::Error::new(
                napi::Status::InvalidArg,
                "durationMs must be a non-negative finite integer",
            ));
        }
        js(self
            .inner
            .count_audio(stopdividingbyfour_runtime::AudioInput::from_ms(
                duration_ms as u64,
            )))
        .map(count)
    }
}

#[cfg(feature = "sniff")]
#[napi]
impl Model {
    #[napi]
    pub fn count_image_bytes(&self, bytes: &[u8], detail: Option<String>) -> napi::Result<u32> {
        let detail = parse_detail(detail)?;
        js(self.inner.count_image_bytes(bytes, detail)).map(count)
    }
}
