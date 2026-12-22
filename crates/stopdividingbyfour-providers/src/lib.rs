//! Token estimates for exact OpenAI and Anthropic request bodies.
//!
//! This crate is an implementation detail. Run `cargo add stopdividingbyfour --features providers`
//! to use it as `stopdividingbyfour::providers`.
//!
//! Each function takes the JSON body of one API. Content that cannot be counted is an error that
//! names where it is, such as `messages[0].content[1]`. Settings that change the prompt without
//! being content, such as a JSON output schema, are not counted.

mod chat_completions;
mod error;
mod json;
mod messages;
mod request;
mod responses;

pub use chat_completions::ChatCompletions;
pub use error::{Error, Result};
pub use messages::Messages;
pub use request::ProviderRequest;
pub use responses::Responses;
use serde::de::DeserializeOwned;
use stopdividingbyfour_runtime::RequestEstimate;

use json::Object;

/// Estimates the input tokens of an Anthropic Messages body (`POST /v1/messages`).
pub fn estimate_messages(json: &str) -> Result<RequestEstimate> {
    estimate::<Messages>(json)
}

/// Estimates the input tokens of an OpenAI Chat Completions body (`POST /v1/chat/completions`).
pub fn estimate_chat_completions(json: &str) -> Result<RequestEstimate> {
    estimate::<ChatCompletions>(json)
}

/// Estimates the input tokens of an OpenAI Responses body (`POST /v1/responses`).
pub fn estimate_responses(json: &str) -> Result<RequestEstimate> {
    estimate::<Responses>(json)
}

fn estimate<T>(json: &str) -> Result<RequestEstimate>
where
    T: DeserializeOwned + TryInto<ProviderRequest, Error = Error>,
{
    // Through a `Value`, serde_json's nesting limit of 127 also covers the fields `T` ignores.
    let Object(body) = serde_json::from_value::<Object<T>>(serde_json::from_str(json)?)?;
    body.try_into()?.estimate()
}
