use std::sync::Arc;

use axum::{
    extract::{Path, State},
    http::StatusCode,
    response::{IntoResponse, Response},
};
use serde_json::json;
use stopdividingbyfour::{providers::GenerateContent, GeminiFraming};

use crate::{
    api::{
        count::CountResponse,
        extract::{GeminiFormat, ModeOverride, RequestPermit, TimedJson},
        json_with_metadata,
    },
    engines::{
        estimate::EstimateCounter, CountResult, Counter, EngineKind, Mode, ResolvedMode, Selection,
        Selector, TextInput,
    },
    error::{ApiError, ErrorFormat, FormattedError},
    App,
};

pub async fn handler(
    State(app): State<Arc<App>>,
    Path(operation): Path<String>,
    RequestPermit(permit, _): RequestPermit<GeminiFormat>,
    ModeOverride(mode, _): ModeOverride<GeminiFormat>,
    TimedJson(body, _): TimedJson<GenerateContent, GeminiFormat>,
) -> Result<Response, FormattedError> {
    let Some(model) = operation.strip_suffix(":countTokens") else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    if mode == Mode::Exact {
        return Err(ApiError::Unsupported.format(ErrorFormat::Gemini));
    }
    let resolved = app
        .select(Selector::Model(model), Mode::Estimate)
        .await
        .map_err(|err| err.format(ErrorFormat::Gemini))?;
    let response = estimate(&app, model.to_owned(), &resolved, body, permit)
        .await
        .map_err(|err| err.format(ErrorFormat::Gemini))?;
    Ok(json_with_metadata(
        json!({"totalTokens": response.result.count}),
        &response.result,
    ))
}

pub(super) async fn estimate(
    app: &App,
    model: String,
    resolved: &Selection,
    body: GenerateContent,
    permit: tokio::sync::OwnedSemaphorePermit,
) -> Result<CountResponse, ApiError> {
    let frame = match resolved {
        Selection::Bound(model) => model.api.and_then(|api| api.gemini_framing),
        Selection::Strict(_) => return Err(ApiError::Unsupported),
        Selection::Missing(..) => None,
    }
    .unwrap_or(GeminiFraming::FALLBACK);
    let (_, counter, fallback) = resolved
        .counter(
            &app.hf_cache,
            Selector::Model(&model),
            Mode::Estimate,
            TextInput::Raw,
        )
        .await?;
    let Counter::Estimate(EstimateCounter::Tokenizer(tokenizer)) = counter else {
        return Err(ApiError::Unsupported);
    };
    tokio::task::spawn_blocking(move || {
        let _permit = permit;
        let estimate = body
            .estimate_with(&model, frame, tokenizer)
            .map_err(|err| ApiError::UnsupportedContent(err.to_string().into()))?;
        Ok(CountResponse {
            result: CountResult {
                tokenizer: tokenizer.name().to_owned(),
                mode: ResolvedMode::Estimate,
                engine: EngineKind::Estimate,
                count: estimate.total(),
            },
            estimator: Some(tokenizer.estimator().as_str().into()),
            fallback: fallback.map(|reason| reason.as_str()),
        })
    })
    .await
    .unwrap_or(Err(ApiError::Internal))
}
