use std::sync::Arc;

use axum::{extract::State, response::Response, routing::post, Router};
use serde::Serialize;
use stopdividingbyfour::providers::{ChatCompletions, Responses};

use crate::{
    api::{
        extract::{EstimateOnly, OpenAiFormat, RequestPermit, TimedJson},
        json_with_metadata,
    },
    error::{ErrorFormat, FormattedError},
    estimate, App,
};

#[derive(Serialize)]
struct OpenAiCountResponse {
    object: &'static str,
    input_tokens: usize,
}

pub(super) fn routes() -> Router<Arc<App>> {
    Router::new()
        .route("/v1/chat/completions/input_tokens", post(chat_completions))
        .route("/v1/responses/input_tokens", post(responses))
}

async fn chat_completions(
    State(app): State<Arc<App>>,
    RequestPermit(permit, _): RequestPermit<OpenAiFormat>,
    _: EstimateOnly<OpenAiFormat>,
    TimedJson(body, _): TimedJson<ChatCompletions, OpenAiFormat>,
) -> Result<Response, FormattedError> {
    let (tokenizer, input_tokens) = estimate::provider(&app, body, permit)
        .await
        .map_err(|err| err.format(ErrorFormat::OpenAi))?;
    let response = OpenAiCountResponse {
        object: "chat.completion.input_tokens",
        input_tokens,
    };
    Ok(json_with_metadata(response, Some(&tokenizer)))
}

async fn responses(
    State(app): State<Arc<App>>,
    RequestPermit(permit, _): RequestPermit<OpenAiFormat>,
    _: EstimateOnly<OpenAiFormat>,
    TimedJson(body, _): TimedJson<Responses, OpenAiFormat>,
) -> Result<Response, FormattedError> {
    let (tokenizer, input_tokens) = estimate::provider(&app, body, permit)
        .await
        .map_err(|err| err.format(ErrorFormat::OpenAi))?;

    let response = OpenAiCountResponse {
        object: "response.input_tokens",
        input_tokens,
    };
    Ok(json_with_metadata(response, Some(&tokenizer)))
}
