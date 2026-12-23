pub mod anthropic;
pub mod count;
pub mod extract;
pub mod gemini;
pub mod openai;
pub mod passthrough;

use axum::{
    http::{HeaderName, HeaderValue},
    response::{IntoResponse, Response},
    Json,
};
use serde::Serialize;

const HEADER_TOKENIZER: HeaderName = HeaderName::from_static("x-tokenizer");
const HEADER_ENGINE: HeaderName = HeaderName::from_static("x-token-count-engine");

pub fn json_with_metadata<T: Serialize>(body: T, tokenizer: Option<&str>) -> Response {
    let mut response = Json(body).into_response();
    let headers = response.headers_mut();
    if let Some(value) = tokenizer.and_then(|name| HeaderValue::from_str(name).ok()) {
        headers.insert(HEADER_TOKENIZER, value);
    }
    headers.insert(HEADER_ENGINE, HeaderValue::from_static("estimate"));
    response
}
