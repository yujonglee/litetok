use std::sync::Arc;

use axum::{
    body::Body,
    extract::Path,
    http::{header, HeaderValue, StatusCode},
    response::{IntoResponse, Response},
    Extension,
};

use super::HEADER_ENGINE;
use crate::{
    api::extract::{
        AnthropicFormat, GeminiFormat, NativeFormat, OpenAiFormat, RequestPermit, TimedBytes,
    },
    error::{ApiError, ErrorFormat, FormattedError},
    upstream::{self, AnthropicHeaders, UpstreamReply},
    UpstreamConfig,
};

pub async fn responses_handler(
    Extension(upstream): Extension<Arc<UpstreamConfig>>,
    RequestPermit(permit, _): RequestPermit<OpenAiFormat>,
    TimedBytes(body, _): TimedBytes<OpenAiFormat>,
) -> Result<Response, FormattedError> {
    let reply = upstream::responses(&upstream, body, Arc::new(permit)).await;
    passthrough_response(reply, ErrorFormat::OpenAi).await
}

pub async fn grok_handler(
    Extension(upstream): Extension<Arc<UpstreamConfig>>,
    RequestPermit(permit, _): RequestPermit<NativeFormat>,
    TimedBytes(body, _): TimedBytes<NativeFormat>,
) -> Result<Response, FormattedError> {
    let reply = upstream::grok(&upstream, body, Arc::new(permit)).await;
    passthrough_response(reply, ErrorFormat::Native).await
}

pub async fn anthropic_handler(
    Extension(upstream): Extension<Arc<UpstreamConfig>>,
    RequestPermit(permit, _): RequestPermit<AnthropicFormat>,
    headers: AnthropicHeaders,
    TimedBytes(body, _): TimedBytes<AnthropicFormat>,
) -> Result<Response, FormattedError> {
    let reply = upstream::anthropic(&upstream, headers, body, Arc::new(permit)).await;
    passthrough_response(reply, ErrorFormat::Anthropic).await
}

pub async fn gemini_handler(
    Extension(upstream): Extension<Arc<UpstreamConfig>>,
    Extension(version): Extension<&'static str>,
    Path(operation): Path<String>,
    RequestPermit(permit, _): RequestPermit<GeminiFormat>,
    TimedBytes(body, _): TimedBytes<GeminiFormat>,
) -> Result<Response, FormattedError> {
    // Axum captures the whole segment. Only allow the count operation and a single
    // model ID after percent decoding, since the upstream uses the server's key.
    let Some(model) = operation.strip_suffix(":countTokens") else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let reply = upstream::gemini(&upstream, version, model, body, Arc::new(permit)).await;
    passthrough_response(reply, ErrorFormat::Gemini).await
}

async fn passthrough_response(
    reply: Result<UpstreamReply, ApiError>,
    format: ErrorFormat,
) -> Result<Response, FormattedError> {
    let reply = reply.map_err(|err| err.format(format))?;
    let status = reply.status;
    let content_type = reply.content_type.clone();
    let body = if status.is_success() {
        reply.stream()
    } else {
        Body::from(reply.buffered().await.map_err(|err| err.format(format))?)
    };
    let mut response = (status, body).into_response();
    let headers = response.headers_mut();
    headers.insert(header::CONTENT_TYPE, content_type);
    headers.insert(HEADER_ENGINE, HeaderValue::from_static("passthrough"));
    Ok(response)
}
