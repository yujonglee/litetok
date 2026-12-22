use napi_derive::napi;
use stopdividingbyfour_providers as providers;

use crate::error::{count, js};

/// Estimated input tokens of a provider request body.
#[napi(object)]
pub struct RequestEstimate {
    pub total: u32,
    pub text: u32,
    pub image: u32,
    pub audio: u32,
    pub overhead: u32,
    /// Whether the estimator was trained on provider counts of requests with this shape.
    pub calibrated: bool,
}

fn convert(
    result: providers::Result<stopdividingbyfour_runtime::RequestEstimate>,
) -> napi::Result<RequestEstimate> {
    js(result).map(|estimate| RequestEstimate {
        total: count(estimate.total()),
        text: count(estimate.tokens.text),
        image: count(estimate.tokens.image),
        audio: count(estimate.tokens.audio),
        overhead: count(estimate.tokens.overhead),
        calibrated: estimate.calibrated,
    })
}

/// Estimated input tokens of an Anthropic Messages body (`POST /v1/messages`).
#[napi(ts_args_type = "body: { model: string; messages: ReadonlyArray<object> }")]
pub fn estimate_messages(json: String) -> napi::Result<RequestEstimate> {
    convert(providers::estimate_messages(&json))
}

/// Estimated input tokens of an OpenAI Chat Completions body (`POST /v1/chat/completions`).
#[napi(ts_args_type = "body: { model: string; messages: ReadonlyArray<object> }")]
pub fn estimate_chat_completions(json: String) -> napi::Result<RequestEstimate> {
    convert(providers::estimate_chat_completions(&json))
}

/// Estimated input tokens of an OpenAI Responses body (`POST /v1/responses`).
#[napi(ts_args_type = "body: { model?: string; input?: string | ReadonlyArray<object> | null }")]
pub fn estimate_responses(json: String) -> napi::Result<RequestEstimate> {
    convert(providers::estimate_responses(&json))
}
