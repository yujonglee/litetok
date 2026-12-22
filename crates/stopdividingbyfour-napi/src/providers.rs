use napi::{Env, JsString};
use napi_derive::napi;
use stopdividingbyfour_providers::{self as providers, FieldCase};

use crate::error::{count, js, slice_bytes, with_js_str};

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

/// Fixed tokens a model adds around a request. A missing value is the base model's. Each is an
/// integer from 0 to 65535.
#[napi(object)]
pub struct Framing {
    /// Added for every message.
    pub per_message: Option<u32>,
    /// Added for every message that has a name.
    pub per_name: Option<u32>,
    /// Added once, for the start of the reply.
    pub reply: Option<u32>,
    /// Added when the request has a system prompt outside its messages.
    pub system: Option<u32>,
    /// Added around tools and tool calls.
    pub tools: Option<ToolFraming>,
}

/// Fixed tokens a model adds for tools, without the texts of the tools and calls.
#[napi(object)]
pub struct ToolFraming {
    /// Added once when the request has any tool.
    pub present: Option<u32>,
    /// Added in place of `present` when `tool_choice` is `auto` without parallel calls.
    pub present_serial: Option<u32>,
    /// Added when the model must call some tool.
    pub choice_any: Option<u32>,
    /// Added when the model must call one named tool.
    pub choice_tool: Option<u32>,
    /// Added for every message with exactly one tool call.
    pub single_call: Option<u32>,
    /// Added for every message with several tool calls.
    pub parallel_turn: Option<u32>,
    /// Added for every tool call in a message with several.
    pub parallel_call: Option<u32>,
    /// Added for every top-level input of a tool call.
    pub per_input: Option<u32>,
}

/// A model that is not built in, or a correction to one that is.
#[napi(object)]
pub struct CustomModel {
    /// The `model` of the request bodies.
    pub id: String,
    /// The model in `requestModels()` that supplies the text and image counts, and any framing
    /// value left out. May be left out when `id` is itself in `requestModels()`.
    pub base: Option<String>,
    pub framing: Option<Framing>,
}

/// The request estimates, with custom models added to the built-in ones.
#[napi]
pub struct Estimator(providers::Estimator, Option<String>);

#[napi]
impl Estimator {
    /// A custom model takes precedence over a built-in one with the same ID.
    #[napi(
        constructor,
        ts_args_type = "options?: { models?: ReadonlyArray<CustomModel> }"
    )]
    pub fn new(models: String, registry: Option<String>) -> napi::Result<Self> {
        let registry = registry.map(|json| providers::Registry::from_json(&json));
        let (registry, error) = match registry.transpose() {
            Ok(registry) => (registry, None),
            Err(error) => (None, Some(error.to_string())),
        };
        js(providers::Estimator::from_json(
            &models,
            FieldCase::Camel,
            registry,
        ))
        .map(|estimator| Self(estimator, error))
    }

    /// The version of the fetched data, or `null` when only the built-in data is in use.
    #[napi(getter)]
    pub fn registry_version(&self) -> Option<u32> {
        self.0.registry_version()
    }

    /// Why `fetch` fell back to the built-in data, or `null`.
    #[napi(getter)]
    pub fn registry_error(&self) -> Option<String> {
        self.1.clone()
    }

    /// Estimated input tokens of an Anthropic Messages body (`POST /v1/messages`).
    #[napi(ts_args_type = "body: { model: string; messages: ReadonlyArray<object> }")]
    pub fn estimate_messages(&self, json: String) -> napi::Result<RequestEstimate> {
        convert(self.0.estimate_messages(&json))
    }

    /// Estimated input tokens of an OpenAI Chat Completions body (`POST /v1/chat/completions`).
    #[napi(ts_args_type = "body: { model: string; messages: ReadonlyArray<object> }")]
    pub fn estimate_chat_completions(&self, json: String) -> napi::Result<RequestEstimate> {
        convert(self.0.estimate_chat_completions(&json))
    }

    /// Estimated input tokens of an OpenAI Responses body (`POST /v1/responses`).
    #[napi(
        ts_args_type = "body: { model?: string; input?: string | ReadonlyArray<object> | null }"
    )]
    pub fn estimate_responses(&self, json: String) -> napi::Result<RequestEstimate> {
        convert(self.0.estimate_responses(&json))
    }

    /// Estimated input tokens of one nonempty user message.
    #[napi(ts_args_type = "model: string, text: Utf8Text")]
    pub fn estimate_single_user(
        &self,
        env: Env,
        model: JsString<'_>,
        text: &[u8],
        len: Option<u32>,
    ) -> napi::Result<u32> {
        let slice = slice_bytes(text, len)?;
        with_js_str(env, model, |model| {
            js(self.0.estimate_single_user(model, slice)).map(count)
        })
    }
}
