use std::sync::Arc;

use axum::{extract::State, response::Response, routing::post, Router};
use serde::Serialize;
use stopdividingbyfour::providers::Messages;

use crate::{
    api::{
        extract::{AnthropicFormat, EstimateOnly, RequestPermit, TimedJson},
        json_with_metadata,
    },
    error::{ErrorFormat, FormattedError},
    estimate, App,
};

#[derive(Serialize)]
struct AnthropicCountResponse {
    input_tokens: usize,
}

pub(super) fn routes() -> Router<Arc<App>> {
    Router::new().route("/v1/messages/count_tokens", post(handler))
}

async fn handler(
    State(app): State<Arc<App>>,
    RequestPermit(permit, _): RequestPermit<AnthropicFormat>,
    _: EstimateOnly<AnthropicFormat>,
    TimedJson(body, _): TimedJson<Messages, AnthropicFormat>,
) -> Result<Response, FormattedError> {
    let (tokenizer, input_tokens) = estimate::provider(&app, body, permit)
        .await
        .map_err(|err| err.format(ErrorFormat::Anthropic))?;

    let response = AnthropicCountResponse { input_tokens };
    Ok(json_with_metadata(response, Some(&tokenizer)))
}
