pub mod anthropic;
pub mod count;
pub mod openai;
pub mod passthrough;

use std::{borrow::Cow, str::FromStr};

use axum::{
    extract::{FromRequest, Request},
    http::{HeaderMap, HeaderName, HeaderValue},
    response::{IntoResponse, Response},
    Json,
};
use serde::{de::DeserializeOwned, Serialize};
use stopdividingbyfour::{Countable, Framing};
use tokio::sync::OwnedSemaphorePermit;

use crate::{
    engine::{CountResult, Mode},
    error::{ApiError, ErrorFormat, FormattedError},
    App,
};

const HEADER_MODE: &str = "x-token-count-mode";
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

/// Acquires a concurrency permit before buffering the JSON body, with a read timeout.
pub async fn read_json<T: DeserializeOwned>(
    app: &App,
    request: Request,
    format: ErrorFormat,
) -> Result<(T, OwnedSemaphorePermit), FormattedError> {
    let permit = app
        .requests
        .clone()
        .try_acquire_owned()
        .map_err(|_| ApiError::Busy.format(format))?;
    let body = tokio::time::timeout(app.body_timeout, Json::<T>::from_request(request, &()))
        .await
        .map_err(|_| ApiError::Timeout.format(format))?;
    let Json(payload) = body.map_err(|err| ApiError::Json(err.status()).format(format))?;
    Ok((payload, permit))
}

/// Resolves an optional `?mode=...` query parameter or `x-token-count-mode` header override.
pub fn parse_mode_override(query: Option<&str>, headers: &HeaderMap) -> Result<Mode, ApiError> {
    if let Some(raw) = query.and_then(extract_query_mode) {
        return Mode::from_str(raw)
            .map_err(|()| ApiError::InvalidRequest(Cow::Borrowed("invalid mode parameter")));
    }
    if let Some(value) = headers.get(HEADER_MODE) {
        let raw = value
            .to_str()
            .map_err(|_| ApiError::InvalidRequest(Cow::Borrowed("invalid mode header")))?;
        return Mode::from_str(raw.trim())
            .map_err(|()| ApiError::InvalidRequest(Cow::Borrowed("invalid mode header")));
    }
    Ok(Mode::Auto)
}

fn extract_query_mode(query: &str) -> Option<&str> {
    query.split('&').find_map(|pair| {
        let (key, value) = pair.split_once('=')?;
        (key == "mode").then_some(value)
    })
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
