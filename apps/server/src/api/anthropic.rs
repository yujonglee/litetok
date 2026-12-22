use std::sync::Arc;

use axum::{extract::State, response::Response};
use axum_extra::TypedHeader;
use serde::Serialize;
use stopdividingbyfour::providers::Messages;
use stopdividingbyfour_registry::CountProvider;

use crate::{
    api::{
        extract::{
            AnthropicBeta, AnthropicFormat, AnthropicVersion, ModeOverride, RequestPermit,
            TimedRawJson,
        },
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
    version: Option<TypedHeader<AnthropicVersion>>,
    beta: Option<TypedHeader<AnthropicBeta>>,
    TimedRawJson { body, raw, .. }: TimedRawJson<Messages, AnthropicFormat>,
) -> Result<Response, FormattedError> {
    let body = ProviderBody {
        body,
        raw,
        headers: AnthropicHeaders {
            version: version.map(|TypedHeader(AnthropicVersion(value))| value),
            beta: beta.map(|TypedHeader(AnthropicBeta(value))| value),
        },
    };
    let result = count_provider_request(&app, CountProvider::Anthropic, body, mode, permit)
        .await
        .map_err(|err| err.format(ErrorFormat::Anthropic))?;

    let response = AnthropicCountResponse {
        input_tokens: result.count,
    };
    Ok(json_with_metadata(response, &result))
}
