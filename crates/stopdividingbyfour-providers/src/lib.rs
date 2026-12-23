//! Token estimates for OpenAI, Mistral, Anthropic and Gemini request bodies.
//!
//! This crate is an implementation detail. Run `cargo add stopdividingbyfour --features providers`
//! to use it as `stopdividingbyfour::providers`.
//!
//! Each function takes the JSON body of one API. Content that cannot be counted is an error that
//! names where it is, such as `messages[0].content[1]`. Settings that change the prompt without
//! being content, such as a JSON output schema, are not counted.

mod chat_completions;
mod count;
mod definition;
mod error;
mod estimator;
mod gemini;
mod json;
mod messages;
mod registry;
mod request;
mod responses;

pub use chat_completions::ChatCompletions;
pub use count::{count_messages_body, count_text_body, media_tokens, ChatMessage, CountInput};
pub use definition::FieldCase;
pub use error::{Error, Result};
pub use estimator::{Estimator, EstimatorBuilder};
pub use gemini::GenerateContent;
pub use messages::Messages;
pub use registry::{
    HttpClient, Registry, RegistryRequest, MAX_REGISTRY_BYTES, OFFLINE_VARIABLE, REGISTRY_URL,
    URL_VARIABLE,
};
pub use request::ProviderRequest;
pub use responses::Responses;
use serde::de::DeserializeOwned;
use stopdividingbyfour_runtime::RequestEstimate;

/// A provider body whose model can be resolved before validating content for local counting.
pub trait RequestBody: TryInto<ProviderRequest, Error = Error> {
    fn model(&self) -> &str;

    /// Render tools with the same resolved framing used to count the request.
    fn into_request(
        self,
        _frame: stopdividingbyfour_runtime::RequestFrame,
    ) -> Result<ProviderRequest> {
        self.try_into()
    }
}

/// Estimates the input tokens of an Anthropic Messages body (`POST /v1/messages`).
pub fn estimate_messages(json: &str) -> Result<RequestEstimate> {
    estimate::<Messages>(json)
}

/// Estimates the input tokens of an OpenAI Chat Completions body (`POST /v1/chat/completions`).
pub fn estimate_chat_completions(json: &str) -> Result<RequestEstimate> {
    estimate::<ChatCompletions>(json)
}

/// Estimates the input tokens of an OpenAI or Mistral Responses body (`POST /v1/responses`).
pub fn estimate_responses(json: &str) -> Result<RequestEstimate> {
    estimate::<Responses>(json)
}

fn estimate<T>(json: &str) -> Result<RequestEstimate>
where
    T: DeserializeOwned + TryInto<ProviderRequest, Error = Error>,
{
    parse::<T>(json)?.estimate()
}

fn parse<T>(json: &str) -> Result<ProviderRequest>
where
    T: DeserializeOwned + TryInto<ProviderRequest, Error = Error>,
{
    // Through a `Value`, serde_json's nesting limit of 127 also covers the fields `T` ignores.
    let body = serde_json::from_value::<T>(serde_json::from_str(json)?)?;
    body.try_into()
}
