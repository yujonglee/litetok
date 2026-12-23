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

use crate::engines::CountResult;

const HEADER_TOKENIZER: HeaderName = HeaderName::from_static("x-tokenizer");
const HEADER_RESOLVED_MODE: HeaderName = HeaderName::from_static("x-token-count-mode");
const HEADER_ENGINE: HeaderName = HeaderName::from_static("x-token-count-engine");

pub fn json_with_metadata<T: Serialize>(body: T, result: &CountResult) -> Response {
    let mut response = Json(body).into_response();
    let headers = response.headers_mut();
    if let Ok(value) = HeaderValue::from_str(&result.tokenizer) {
        headers.insert(HEADER_TOKENIZER, value);
    }
    headers.insert(
        HEADER_RESOLVED_MODE,
        HeaderValue::from_static(result.mode.into()),
    );
    headers.insert(
        HEADER_ENGINE,
        HeaderValue::from_static(result.engine.into()),
    );
    response
}
