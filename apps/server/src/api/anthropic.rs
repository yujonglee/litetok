use std::sync::Arc;

use axum::{extract::State, response::Response};
use serde::Serialize;
use stopdividingbyfour::providers::Messages;
use stopdividingbyfour_registry::CountProvider;

use crate::{
    api::{
        extract::{AnthropicFormat, ModeOverride, RequestPermit, TimedRawJson},
        json_with_metadata,
    },
    engines::{count_provider_request, ProviderBody},
    error::{ErrorFormat, FormattedError},
    upstream::AnthropicHeaders,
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
    headers: AnthropicHeaders,
    TimedRawJson { body, raw, .. }: TimedRawJson<Messages, AnthropicFormat>,
) -> Result<Response, FormattedError> {
    let body = ProviderBody { body, raw, headers };
    let result = count_provider_request(&app, &[CountProvider::Anthropic], body, mode, permit)
        .await
        .map_err(|err| err.format(ErrorFormat::Anthropic))?;

    let response = AnthropicCountResponse {
        input_tokens: result.count,
    };
    Ok(json_with_metadata(response, &result))
}
