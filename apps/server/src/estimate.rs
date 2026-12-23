use stopdividingbyfour::{
    fallback_text_estimator,
    providers::{media_tokens, RequestBody},
    text_estimator_for_spec, Assignment, AudioCounter, GeminiFraming, ImageCounter, Model,
    ModelSpec, RequestFrame, TextFallback, TextTokenizer, VideoCounter,
};
use stopdividingbyfour_registry::ModelId;
use tokio::sync::OwnedSemaphorePermit;

use crate::{error::ApiError, App};

pub(crate) struct Selection {
    pub spec: ModelSpec,
    pub gemini: GeminiFraming,
    raw: Option<(TextTokenizer, Option<TextFallback>)>,
    request_tokenizer: Option<String>,
}

impl App {
    /// Resolve a local model once. Private mappings replace the whole bundled mapping.
    pub(crate) fn select(&self, id: &str) -> Result<Selection, ApiError> {
        let key = ModelId::new(id).ok_or(ApiError::Unknown)?;
        if let Some(mut spec) = self
            .registry
            .lookup(id)
            .map_err(|_| ApiError::Unavailable)?
        {
            let mut request_tokenizer = None;
            if let Some(base) = spec
                .base()
                .and_then(ModelId::new)
                .and_then(|key| self.catalog.resolve_text(key))
            {
                request_tokenizer = Some(base.tokenizer.id().as_str().to_owned());
                if spec.framing().is_none() {
                    spec = spec
                        .with_framing(base.framing.unwrap_or(stopdividingbyfour::Framing::NONE))
                        .ok_or(ApiError::Unsupported)?;
                }
            }
            return Ok(Selection {
                raw: text_estimator_for_spec(&spec),
                spec,
                request_tokenizer,
                gemini: GeminiFraming::FALLBACK,
            });
        }

        let resolved = self.catalog.resolve_text(key);
        let mut spec = resolved
            .as_ref()
            .map(|entry| entry.spec(id))
            .unwrap_or_default();
        // A catalog entry without a compiled fit differs from a private exclusion.
        let raw = match &resolved {
            None => fallback_text_estimator(None).map(|(weights, reason)| (weights, Some(reason))),
            Some(entry) if entry.tokenizer.estimator.is_none() => {
                fallback_text_estimator(spec.tokenizer())
                    .map(|(weights, reason)| (weights, Some(reason)))
            }
            Some(_) => text_estimator_for_spec(&spec),
        };
        if let Ok(image) = ImageCounter::from_model(id) {
            spec = spec.with_image(image.id());
        }
        if let Ok(audio) = AudioCounter::from_model(id) {
            spec = spec.with_audio(audio.id());
        }
        if let Ok(video) = VideoCounter::from_model(id) {
            spec = spec.with_video(video.id());
        }
        let gemini = resolved
            .as_ref()
            .and_then(|entry| entry.api)
            .and_then(|api| api.gemini_framing)
            .unwrap_or(GeminiFraming::FALLBACK);
        let request_tokenizer = resolved
            .filter(|_| spec.base().is_some())
            .map(|entry| entry.tokenizer.id().as_str().to_owned());
        Ok(Selection {
            spec,
            raw,
            request_tokenizer,
            gemini,
        })
    }
}

impl Selection {
    pub fn raw(&self) -> Result<(TextTokenizer, Option<TextFallback>), ApiError> {
        self.raw.ok_or(ApiError::Unsupported)
    }
}

pub(crate) async fn provider(
    app: &App,
    body: impl RequestBody,
    permit: OwnedSemaphorePermit,
) -> Result<(String, usize), ApiError> {
    let selected = app.select(body.model())?;
    let frame = RequestFrame::from_spec(&selected.spec);
    let request = body.into_request(frame).map_err(unsupported)?;
    tokio::task::spawn_blocking(move || {
        let _permit = permit;
        if let Some(tokenizer) = selected.request_tokenizer {
            if matches!(selected.spec.assignment(), Assignment::Disabled) {
                return Err(ApiError::Unsupported);
            }
            let model = Model::from_spec(request.model(), &selected.spec)
                .map_err(|_| ApiError::Unsupported)?;
            let estimate = request.estimate_with(|_| Ok(model)).map_err(unsupported)?;
            return Ok((tokenizer, estimate.total()));
        }
        let (weights, _) = selected.raw()?;
        let media = media_tokens(&request, &selected.spec)
            .map_err(|reason| ApiError::UnsupportedContent(reason.into()))?;
        let text = weights.count_estimate(request.frame().flatten(&request));
        Ok((weights.name().to_owned(), text.saturating_add(media)))
    })
    .await
    .map_err(|_| ApiError::Internal)?
}

pub(crate) fn unsupported(error: impl std::fmt::Display) -> ApiError {
    ApiError::UnsupportedContent(error.to_string().into())
}
