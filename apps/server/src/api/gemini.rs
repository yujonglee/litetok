use axum::{
    extract::Path,
    http::StatusCode,
    response::{IntoResponse, Response},
};
use serde_json::json;
use stopdividingbyfour::{providers::GenerateContent, text_estimator};

use crate::{
    api::{
        count::CountResponse,
        extract::{GeminiFormat, ModeOverride, RequestPermit, TimedJson},
        json_with_metadata,
    },
    engines::{CountResult, EngineKind, Mode, ResolvedMode},
    error::{ApiError, ErrorFormat, FormattedError},
};

pub async fn handler(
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
    let response = estimate(model.to_owned(), body, permit)
        .await
        .map_err(|err| err.format(ErrorFormat::Gemini))?;
    Ok(json_with_metadata(
        json!({"totalTokens": response.result.count}),
        &response.result,
    ))
}

pub(super) async fn estimate(
    model: String,
    body: GenerateContent,
    permit: tokio::sync::OwnedSemaphorePermit,
) -> Result<CountResponse, ApiError> {
    tokio::task::spawn_blocking(move || {
        let _permit = permit;
        let estimate = body
            .estimate(&model)
            .map_err(|err| ApiError::UnsupportedContent(err.to_string().into()))?;
        let (tokenizer, fallback) = text_estimator(&model).map_err(|_| ApiError::Unsupported)?;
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
