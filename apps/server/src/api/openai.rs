use std::sync::Arc;

use axum::{extract::State, response::Response};
use serde::Serialize;
use stopdividingbyfour::providers::Responses;

use crate::{
    api::{
        extract::{ModeOverride, OpenAiFormat, RequestPermit, TimedJson},
        json_with_metadata,
    },
    engines::count_provider_request,
    error::{ErrorFormat, FormattedError},
    App,
};

#[derive(Serialize)]
struct OpenAiCountResponse {
    object: &'static str,
    input_tokens: usize,
}

pub async fn handler(
    State(app): State<Arc<App>>,
    RequestPermit(permit, _): RequestPermit<OpenAiFormat>,
    ModeOverride(mode, _): ModeOverride<OpenAiFormat>,
    TimedJson(body, _): TimedJson<Responses, OpenAiFormat>,
) -> Result<Response, FormattedError> {
    let result = count_provider_request(&app, body, mode, permit)
        .await
        .map_err(|err| err.format(ErrorFormat::OpenAi))?;

    let response = OpenAiCountResponse {
        object: "response.input_tokens",
        input_tokens: result.count,
    };
    Ok(json_with_metadata(response, &result))
}
