use std::sync::Arc;

use axum::{
    extract::{Path, State},
    http::StatusCode,
    response::{IntoResponse, Response},
    routing::post,
    Router,
};
use serde_json::json;
use stopdividingbyfour::providers::GenerateContent;

use crate::{
    api::{
        extract::{EstimateOnly, GeminiFormat, RequestPermit, TimedJson},
        json_with_metadata,
    },
    error::{ApiError, ErrorFormat, FormattedError},
    estimate::unsupported,
    App,
};

pub(super) fn routes() -> Router<Arc<App>> {
    Router::new()
        .route("/v1/models/{operation}", post(handler))
        .route("/v1beta/models/{operation}", post(handler))
}

async fn handler(
    State(app): State<Arc<App>>,
    Path(operation): Path<String>,
    RequestPermit(permit, _): RequestPermit<GeminiFormat>,
    _: EstimateOnly<GeminiFormat>,
    TimedJson(body, _): TimedJson<GenerateContent, GeminiFormat>,
) -> Result<Response, FormattedError> {
    let Some(model) = operation.strip_suffix(":countTokens") else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let model = model.to_owned();
    let (name, count) = tokio::task::spawn_blocking(move || {
        let _permit = permit;
        let selected = app.select(&model)?;
        let (weights, _) = selected.raw()?;
        let estimate = body
            .estimate_with(&model, selected.gemini, weights)
            .map_err(unsupported)?;
        Ok((weights.name(), estimate.total()))
    })
    .await
    .unwrap_or(Err(ApiError::Internal))
    .map_err(|err| err.format(ErrorFormat::Gemini))?;
    Ok(json_with_metadata(
        json!({"totalTokens": count}),
        Some(name),
    ))
}
