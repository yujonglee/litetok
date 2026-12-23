use napi::bindgen_prelude::{FromNapiValue, JsObjectValue, Object, ValidateNapiValue};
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
    /// Width in pixels.
    pub width: u32,
    /// Height in pixels.
    pub height: u32,
    /// "png", "jpeg", "webp" or "gif".
    #[napi(ts_type = "'png' | 'jpeg' | 'webp' | 'gif'")]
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
    /// Looks up an image counter by its spec name.
    #[napi(constructor)]
    pub fn new(env: Env, name: JsString<'_>) -> napi::Result<Self> {
        with_js_str(env, name, |name| {
            js(stopdividingbyfour_runtime::ImageCounter::from_name(name)).map(Self::from)
        })
    }

    /// Looks up an image counter by its spec name. Same as new ImageCounter(name).
    #[napi(factory)]
    pub fn from_name(env: Env, name: JsString<'_>) -> napi::Result<Self> {
        Self::new(env, name)
    }

    /// Looks up an image counter by provider model ID.
    #[napi(factory)]
    pub fn from_model(env: Env, model: JsString<'_>) -> napi::Result<Self> {
        with_js_str(env, model, |model| {
            js(stopdividingbyfour_runtime::ImageCounter::from_model(model)).map(Self::from)
        })
    }

    /// The spec name.
    #[napi(getter)]
    pub fn name(&self) -> &'static str {
        self.inner.name()
    }

    /// Tokens for an image of this size in pixels. `detail` is "auto", "low" or "high", and "auto" when left out.
    #[napi(strict)]
    pub fn count(
        &self,
        width: f64,
        height: f64,
        #[napi(ts_arg_type = "'auto' | 'low' | 'high' | null")] detail: Option<String>,
    ) -> napi::Result<u32> {
        let detail = parse_detail(detail)?;
        let input = js(binding::image_input_from_f64(width, height, detail))?;
        Ok(count(self.inner.count(input)))
    }
}

#[cfg(feature = "sniff")]
#[napi]
impl ImageCounter {
    /// Tokens for PNG, JPEG, WebP, or GIF data, with the size read from its header. `detail` is "auto", "low" or "high", and "auto" when left out.
    #[napi(strict)]
    pub fn count_bytes(
        &self,
        bytes: &[u8],
        #[napi(ts_arg_type = "'auto' | 'low' | 'high' | null")] detail: Option<String>,
    ) -> napi::Result<u32> {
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
    /// Looks up an audio counter by its spec name.
    #[napi(constructor)]
    pub fn new(env: Env, name: JsString<'_>) -> napi::Result<Self> {
        with_js_str(env, name, |name| {
            js(stopdividingbyfour_runtime::AudioCounter::from_name(name)).map(Self::from)
        })
    }

    /// Looks up an audio counter by its spec name. Same as new AudioCounter(name).
    #[napi(factory)]
    pub fn from_name(env: Env, name: JsString<'_>) -> napi::Result<Self> {
        Self::new(env, name)
    }

    /// Looks up an audio counter by provider model ID.
    #[napi(factory)]
    pub fn from_model(env: Env, model: JsString<'_>) -> napi::Result<Self> {
        with_js_str(env, model, |model| {
            js(stopdividingbyfour_runtime::AudioCounter::from_model(model)).map(Self::from)
        })
    }

    /// The spec name.
    #[napi(getter)]
    pub fn name(&self) -> &'static str {
        self.inner.name()
    }

    /// Tokens for `durationMs` milliseconds of audio.
    #[napi(strict)]
    pub fn count(&self, duration_ms: f64) -> napi::Result<u32> {
        let input = js(binding::audio_input_from_f64(duration_ms))?;
        Ok(count(self.inner.count(input)))
    }
}

/// Input metadata for video models with spatial or frame-count rules.
#[napi(object, object_from_js = false)]
#[derive(Default)]
pub struct VideoMetadata {
    /// Frame width in pixels, paired with height.
    pub width: Option<f64>,
    /// Frame height in pixels, paired with width.
    pub height: Option<f64>,
    /// Number of frames in the clipped source before sampling.
    pub source_frames: Option<f64>,
    /// Actual frame count after sampling. Omit FPS and sourceFrames when supplied.
    pub sampled_frames: Option<f64>,
}

// Strict argument validation checks the object itself. Validate its fields too,
// so a nonnumeric dimension reports InvalidArg instead of N-API's NumberExpected.
impl ValidateNapiValue for VideoMetadata {}

impl FromNapiValue for VideoMetadata {
    unsafe fn from_napi_value(
        env: napi::sys::napi_env,
        value: napi::sys::napi_value,
    ) -> napi::Result<Self> {
        let metadata = Object::from_raw(env, value);
        Ok(Self {
            width: metadata.get_named_property("width")?,
            height: metadata.get_named_property("height")?,
            source_frames: metadata.get_named_property("sourceFrames")?,
            sampled_frames: metadata.get_named_property("sampledFrames")?,
        })
    }
}

fn video_input(
    duration_ms: f64,
    resolution: Option<String>,
    fps: Option<f64>,
    include_audio: Option<bool>,
    metadata: Option<VideoMetadata>,
) -> napi::Result<stopdividingbyfour_runtime::VideoInput> {
    let input = js(binding::video_input(
        js(binding::duration_from_f64(duration_ms))?,
        resolution.as_deref().unwrap_or("default"),
        fps,
        include_audio.unwrap_or(true),
    ))?;
    let metadata = metadata.unwrap_or_default();
    js(binding::video_metadata(
        input,
        js(binding::video_field_from_f64(metadata.width))?,
        js(binding::video_field_from_f64(metadata.height))?,
        js(binding::video_field_from_f64(metadata.source_frames))?,
        js(binding::video_field_from_f64(metadata.sampled_frames))?,
    ))
}

/// A supported video token counter, looked up by spec name or model ID.
#[napi]
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct VideoCounter {
    inner: stopdividingbyfour_runtime::VideoCounter,
}

impl VideoCounter {
    pub fn inner(&self) -> stopdividingbyfour_runtime::VideoCounter {
        self.inner
    }
}

impl From<stopdividingbyfour_runtime::VideoCounter> for VideoCounter {
    fn from(inner: stopdividingbyfour_runtime::VideoCounter) -> Self {
        Self { inner }
    }
}

#[napi]
impl VideoCounter {
    /// Looks up a video counter by its spec name.
    #[napi(constructor)]
    pub fn new(env: Env, name: JsString<'_>) -> napi::Result<Self> {
        with_js_str(env, name, |name| {
            js(stopdividingbyfour_runtime::VideoCounter::from_name(name)).map(Self::from)
        })
    }

    /// Looks up a video counter by its spec name. Same as new VideoCounter(name).
    #[napi(factory)]
    pub fn from_name(env: Env, name: JsString<'_>) -> napi::Result<Self> {
        Self::new(env, name)
    }

    /// Looks up a video counter by provider model ID.
    #[napi(factory)]
    pub fn from_model(env: Env, model: JsString<'_>) -> napi::Result<Self> {
        with_js_str(env, model, |model| {
            js(stopdividingbyfour_runtime::VideoCounter::from_model(model)).map(Self::from)
        })
    }

    /// The spec name.
    #[napi(getter)]
    pub fn name(&self) -> &'static str {
        self.inner.name()
    }

    /// Video estimate using model defaults and optional frame metadata.
    #[napi(
        strict,
        ts_args_type = "durationMs: number, resolution?: 'default' | 'low' | 'medium' | 'high', fps?: number, includeAudio?: boolean, metadata?: VideoMetadata"
    )]
    pub fn count(
        &self,
        duration_ms: f64,
        resolution: Option<String>,
        fps: Option<f64>,
        include_audio: Option<bool>,
        metadata: Option<VideoMetadata>,
    ) -> napi::Result<u32> {
        let input = video_input(duration_ms, resolution, fps, include_audio, metadata)?;
        js(self.inner.count(input)).map(count)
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
    /// Looks up a model by provider model ID.
    #[napi(constructor)]
    pub fn new(env: Env, id: JsString<'_>) -> napi::Result<Self> {
        with_js_str(env, id, |id| {
            js(stopdividingbyfour_runtime::Model::from_id(id)).map(|inner| Self { inner })
        })
    }

    /// Looks up a model by provider model ID. Same as new Model(id).
    #[napi(factory)]
    pub fn from_id(env: Env, id: JsString<'_>) -> napi::Result<Self> {
        Self::new(env, id)
    }

    /// The model ID.
    #[napi(getter)]
    pub fn id(&self) -> &str {
        self.inner.id()
    }

    /// The text tokenizer, or `null` when the model has none.
    #[napi(getter)]
    pub fn text(&self) -> Option<TextTokenizer> {
        self.inner.text().map(TextTokenizer::from)
    }

    /// The image counter, or `null` when the model has none.
    #[napi(getter)]
    pub fn image(&self) -> Option<ImageCounter> {
        self.inner.image().map(ImageCounter::from)
    }

    /// The audio counter, or `null` when the model has none.
    #[napi(getter)]
    pub fn audio(&self) -> Option<AudioCounter> {
        self.inner.audio().map(AudioCounter::from)
    }

    /// The video counter, or `null` when the model has none.
    #[napi(getter)]
    pub fn video(&self) -> Option<VideoCounter> {
        self.inner.video().map(VideoCounter::from)
    }

    /// Tokens for an image of this size in pixels. `detail` is "auto", "low" or "high", and "auto" when left out.
    #[napi(strict)]
    pub fn count_image(
        &self,
        width: f64,
        height: f64,
        #[napi(ts_arg_type = "'auto' | 'low' | 'high' | null")] detail: Option<String>,
    ) -> napi::Result<u32> {
        let detail = parse_detail(detail)?;
        let input = js(binding::image_input_from_f64(width, height, detail))?;
        js(self.inner.count_image(input)).map(count)
    }

    /// Video estimate using model defaults and optional frame metadata.
    #[napi(
        strict,
        ts_args_type = "durationMs: number, resolution?: 'default' | 'low' | 'medium' | 'high', fps?: number, includeAudio?: boolean, metadata?: VideoMetadata"
    )]
    pub fn count_video(
        &self,
        duration_ms: f64,
        resolution: Option<String>,
        fps: Option<f64>,
        include_audio: Option<bool>,
        metadata: Option<VideoMetadata>,
    ) -> napi::Result<u32> {
        let input = video_input(duration_ms, resolution, fps, include_audio, metadata)?;
        js(self.inner.count_video(input)).map(count)
    }

    /// Tokens for `durationMs` milliseconds of audio.
    #[napi(strict)]
    pub fn count_audio(&self, duration_ms: f64) -> napi::Result<u32> {
        let input = js(binding::audio_input_from_f64(duration_ms))?;
        js(self.inner.count_audio(input)).map(count)
    }
}

#[cfg(feature = "sniff")]
#[napi]
impl Model {
    /// Tokens for PNG, JPEG, WebP, or GIF data, with the size read from its header. `detail` is "auto", "low" or "high", and "auto" when left out.
    #[napi(strict)]
    pub fn count_image_bytes(
        &self,
        bytes: &[u8],
        #[napi(ts_arg_type = "'auto' | 'low' | 'high' | null")] detail: Option<String>,
    ) -> napi::Result<u32> {
        let detail = parse_detail(detail)?;
        js(self.inner.count_image_bytes(bytes, detail)).map(count)
    }
}
