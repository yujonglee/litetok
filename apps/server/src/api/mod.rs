pub mod anthropic;
pub mod count;
pub mod extract;
pub mod openai;
pub mod passthrough;

use axum::{
    http::{HeaderName, HeaderValue},
    response::{IntoResponse, Response},
    Json,
};
use serde::Serialize;
use stopdividingbyfour::{Countable, Framing};

use crate::{engines::CountResult, error::ApiError};

const HEADER_TOKENIZER: HeaderName = HeaderName::from_static("x-tokenizer");
const HEADER_RESOLVED_MODE: HeaderName = HeaderName::from_static("x-token-count-mode");
const HEADER_ENGINE: HeaderName = HeaderName::from_static("x-token-count-engine");

/// Extracted text segments plus optional fixed chat framing tokens.
pub struct TextBatch {
    pub texts: Vec<String>,
    pub overhead: usize,
}

impl TextBatch {
    pub fn new() -> Self {
        Self {
            texts: Vec::new(),
            overhead: 0,
        }
    }

    pub fn push(&mut self, text: String) {
        self.texts.push(text);
    }

    pub fn add_overhead(&mut self, tokens: usize) {
        self.overhead += tokens;
    }

    pub fn add_chat_framing(&mut self, framing: Framing, message_count: usize, named_count: usize) {
        self.overhead +=
            framing.per_message * message_count + framing.per_name * named_count + framing.reply;
    }
}

impl Countable for TextBatch {
    fn texts(&self, each: &mut dyn FnMut(&str)) {
        for text in &self.texts {
            each(text);
        }
    }

    fn overhead(&self) -> usize {
        self.overhead
    }
}

pub fn json_with_metadata<T: Serialize>(body: T, result: &CountResult) -> Response {
    let mut response = Json(body).into_response();
    let headers = response.headers_mut();
    if let Ok(value) = HeaderValue::from_str(&result.tokenizer) {
        headers.insert(HEADER_TOKENIZER, value);
    }
    headers.insert(
        HEADER_RESOLVED_MODE,
        HeaderValue::from_static(result.mode.as_str()),
    );
    headers.insert(
        HEADER_ENGINE,
        HeaderValue::from_static(result.engine.as_str()),
    );
    response
}

pub fn push_json_value(batch: &mut TextBatch, value: &serde_json::Value) -> Result<(), ApiError> {
    let serialized = serde_json::to_string(value).map_err(|_| ApiError::Internal)?;
    batch.push(serialized);
    Ok(())
}
