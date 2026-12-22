use std::sync::Arc;

use axum::{extract::State, response::Response};
use serde::Serialize;
use stopdividingbyfour::providers::Messages;

use crate::{
    api::{
        extract::{AnthropicFormat, ModeOverride, RequestPermit, TimedJson},
        json_with_metadata,
    },
    engines::count_provider_request,
    error::{ErrorFormat, FormattedError},
    App,
};

#[derive(Serialize)]
struct AnthropicCountResponse {
    input_tokens: usize,
}

pub async fn handler(
    State(app): State<Arc<App>>,
    RequestPermit(permit, _): RequestPermit<AnthropicFormat>,
    ModeOverride(mode, _): ModeOverride<AnthropicFormat>,
    TimedJson(body, _): TimedJson<Messages, AnthropicFormat>,
) -> Result<Response, FormattedError> {
    let result = count_provider_request(&app, body, mode, permit)
        .await
        .map_err(|err| err.format(ErrorFormat::Anthropic))?;

    let response = AnthropicCountResponse {
        input_tokens: result.count,
    };
    Ok(json_with_metadata(response, &result))
}
