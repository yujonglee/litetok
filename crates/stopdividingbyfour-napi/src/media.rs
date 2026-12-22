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
    pub fn count(&self, width: f64, height: f64, detail: Option<String>) -> napi::Result<u32> {
        let detail = parse_detail(detail)?;
        let input = js(binding::image_input_from_f64(width, height, detail))?;
        Ok(count(self.inner.count(input)))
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
        let input = js(binding::audio_input_from_f64(duration_ms))?;
        Ok(count(self.inner.count(input)))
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
        width: f64,
        height: f64,
        detail: Option<String>,
    ) -> napi::Result<u32> {
        let detail = parse_detail(detail)?;
        let input = js(binding::image_input_from_f64(width, height, detail))?;
        js(self.inner.count_image(input)).map(count)
    }

    #[napi]
    pub fn count_audio(&self, duration_ms: f64) -> napi::Result<u32> {
        let input = js(binding::audio_input_from_f64(duration_ms))?;
        js(self.inner.count_audio(input)).map(count)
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
