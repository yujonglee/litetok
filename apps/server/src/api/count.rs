use std::sync::Arc;

use axum::{extract::State, response::Response, routing::post, Router};
use serde::{Deserialize, Serialize};
use stopdividingbyfour::{
    binding, providers::JsonObject, AudioCounter, ImageCounter, VideoCounter,
};

use crate::{
    api::{
        extract::{EstimateOnly, NativeFormat, RequestPermit, TimedJson},
        json_with_metadata,
    },
    error::{ApiError, ErrorFormat, FormattedError},
    estimate::{unsupported, Selection},
    App,
};

/// Missing, scalar and array are distinct even for zero or one item.
#[derive(Default, Deserialize, Serialize)]
#[serde(untagged)]
enum Input<T> {
    #[default]
    #[serde(skip)]
    Missing,
    One(T),
    Many(Vec<T>),
}

impl<T> Input<T> {
    fn missing(&self) -> bool {
        matches!(self, Self::Missing)
    }

    fn estimate(
        self,
        mut count: impl FnMut(T) -> Result<usize, ApiError>,
    ) -> Result<Input<usize>, ApiError> {
        match self {
            Self::Missing => Ok(Input::Missing),
            Self::One(value) => count(value).map(Input::One),
            Self::Many(items) => items
                .into_iter()
                .map(count)
                .collect::<Result<_, _>>()
                .map(Input::Many),
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Image {
    width: u32,
    height: u32,
    detail: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Audio {
    duration_ms: u64,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Video {
    duration_ms: u64,
    resolution: Option<String>,
    fps: Option<f64>,
    include_audio: Option<bool>,
    width: Option<u32>,
    height: Option<u32>,
    source_frames: Option<u32>,
    sampled_frames: Option<u32>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CountRequest {
    model: String,
    #[serde(default)]
    text: Input<String>,
    #[serde(default)]
    image: Input<JsonObject<Image>>,
    #[serde(default)]
    audio: Input<JsonObject<Audio>>,
    #[serde(default)]
    video: Input<JsonObject<Video>>,
}

#[derive(Serialize)]
struct Counts {
    #[serde(skip_serializing_if = "Input::missing")]
    text: Input<usize>,
    #[serde(skip_serializing_if = "Input::missing")]
    image: Input<usize>,
    #[serde(skip_serializing_if = "Input::missing")]
    audio: Input<usize>,
    #[serde(skip_serializing_if = "Input::missing")]
    video: Input<usize>,
}

impl CountRequest {
    fn estimate(self, selected: Selection) -> Result<Response, ApiError> {
        if self.text.missing()
            && self.image.missing()
            && self.audio.missing()
            && self.video.missing()
        {
            return Err(ApiError::InvalidRequest(
                "provide text, image, audio or video".into(),
            ));
        }
        let raw = (!self.text.missing()).then(|| selected.raw()).transpose()?;
        let image = selected
            .spec
            .image()
            .and_then(|id| ImageCounter::from_name(id).ok());
        let audio = selected
            .spec
            .audio()
            .and_then(|id| AudioCounter::from_name(id).ok());
        let video = selected
            .spec
            .video()
            .and_then(|id| VideoCounter::from_name(id).ok());
        let counts = Counts {
            text: self.text.estimate(|text| {
                let (weights, _) = raw.ok_or(ApiError::Unsupported)?;
                binding::count_estimate(weights, text).map_err(unsupported)
            })?,
            image: self.image.estimate(|JsonObject(input)| {
                let detail = binding::parse_image_detail(input.detail.as_deref().unwrap_or("auto"))
                    .map_err(unsupported)?;
                image
                    .ok_or_else(|| unsupported("images cannot be counted for this model"))?
                    .count_dims(input.width, input.height, detail)
                    .map_err(unsupported)
            })?,
            audio: self.audio.estimate(|JsonObject(input)| {
                Ok(audio
                    .ok_or_else(|| unsupported("audio cannot be counted for this model"))?
                    .count_ms(input.duration_ms))
            })?,
            video: self.video.estimate(|JsonObject(input)| {
                let clip = binding::video_input(
                    input.duration_ms,
                    input.resolution.as_deref().unwrap_or("default"),
                    input.fps,
                    input.include_audio.unwrap_or(true),
                )
                .map_err(unsupported)?;
                let clip = binding::video_metadata(
                    clip,
                    input.width,
                    input.height,
                    input.source_frames,
                    input.sampled_frames,
                )
                .map_err(unsupported)?;
                video
                    .ok_or_else(|| unsupported("video cannot be counted for this model"))?
                    .count(clip)
                    .map_err(unsupported)
            })?,
        };
        let mut response = json_with_metadata(counts, raw.map(|(weights, _)| weights.name()));
        if let Some((_, Some(reason))) = raw {
            response.headers_mut().insert(
                "x-token-count-fallback",
                axum::http::HeaderValue::from_static(reason.as_str()),
            );
        }
        Ok(response)
    }
}

pub(super) fn routes() -> Router<Arc<App>> {
    Router::new().route("/count", post(handler))
}

async fn handler(
    State(app): State<Arc<App>>,
    RequestPermit(permit, _): RequestPermit<NativeFormat>,
    _: EstimateOnly<NativeFormat>,
    TimedJson(JsonObject(body), _): TimedJson<JsonObject<CountRequest>, NativeFormat>,
) -> Result<Response, FormattedError> {
    tokio::task::spawn_blocking(move || {
        let _permit = permit;
        let selected = app.select(&body.model)?;
        body.estimate(selected)
    })
    .await
    .unwrap_or(Err(ApiError::Internal))
    .map_err(|err| err.format(ErrorFormat::Native))
}
