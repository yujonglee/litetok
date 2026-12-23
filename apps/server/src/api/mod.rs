mod anthropic;
mod count;
mod extract;
mod gemini;
mod openai;
mod passthrough;

use std::sync::Arc;

use axum::{
    http::{HeaderName, HeaderValue},
    response::{IntoResponse, Response},
    Json, Router,
};
use serde::Serialize;

use crate::{App, Upstreams};

const HEADER_TOKENIZER: HeaderName = HeaderName::from_static("x-tokenizer");
const HEADER_ENGINE: HeaderName = HeaderName::from_static("x-token-count-engine");

pub(super) fn routes(upstreams: &Upstreams) -> Router<Arc<App>> {
    count::routes()
        .merge(openai::routes())
        .merge(anthropic::routes())
        .merge(gemini::routes())
        .merge(passthrough::routes(upstreams))
}

fn json_with_metadata<T: Serialize>(body: T, tokenizer: Option<&str>) -> Response {
    let mut response = Json(body).into_response();
    let headers = response.headers_mut();
    if let Some(value) = tokenizer.and_then(|name| HeaderValue::from_str(name).ok()) {
        headers.insert(HEADER_TOKENIZER, value);
    }
    headers.insert(HEADER_ENGINE, HeaderValue::from_static("estimate"));
    response
}
