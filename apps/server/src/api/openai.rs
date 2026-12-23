use std::sync::Arc;

use axum::{extract::State, response::Response};
use serde::Serialize;
use stopdividingbyfour::providers::{ChatCompletions, Responses};
use stopdividingbyfour_registry::CountProvider;

use crate::{
    api::{
        extract::{ModeOverride, OpenAiFormat, RequestPermit, TimedJson, TimedRawJson},
        json_with_metadata,
    },
    engines::{count_chat_completions, count_provider_request, ProviderBody},
    error::{ErrorFormat, FormattedError},
    upstream::AnthropicHeaders,
    App,
};

#[derive(Serialize)]
struct OpenAiCountResponse {
    object: &'static str,
    input_tokens: usize,
}

pub async fn chat_completions(
    State(app): State<Arc<App>>,
    RequestPermit(permit, _): RequestPermit<OpenAiFormat>,
    ModeOverride(mode, _): ModeOverride<OpenAiFormat>,
    TimedJson(body, _): TimedJson<ChatCompletions, OpenAiFormat>,
) -> Result<Response, FormattedError> {
    let result = count_chat_completions(&app, body, mode, permit)
        .await
        .map_err(|err| err.format(ErrorFormat::OpenAi))?;
    let response = OpenAiCountResponse {
        object: "chat.completion.input_tokens",
        input_tokens: result.count,
    };
    Ok(json_with_metadata(response, &result))
}

pub async fn handler(
    State(app): State<Arc<App>>,
    RequestPermit(permit, _): RequestPermit<OpenAiFormat>,
    ModeOverride(mode, _): ModeOverride<OpenAiFormat>,
    TimedRawJson { body, raw, .. }: TimedRawJson<Responses, OpenAiFormat>,
) -> Result<Response, FormattedError> {
    let body = ProviderBody {
        body,
        raw,
        headers: AnthropicHeaders::default(),
    };
    let providers = [CountProvider::OpenAi, CountProvider::Mistral];
    let result = count_provider_request(&app, &providers, body, mode, permit)
        .await
        .map_err(|err| err.format(ErrorFormat::OpenAi))?;

    let response = OpenAiCountResponse {
        object: "response.input_tokens",
        input_tokens: result.count,
    };
    Ok(json_with_metadata(response, &result))
}
