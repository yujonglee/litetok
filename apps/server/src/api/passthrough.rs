use std::sync::Arc;

use axum::{
    extract::State,
    http::{header, HeaderName, HeaderValue},
    response::{IntoResponse, Response},
};
use axum_extra::TypedHeader;

use crate::{
    api::extract::{
        AnthropicBeta, AnthropicFormat, AnthropicVersion, NativeFormat, OpenAiFormat,
        RequestPermit, TimedBytes,
    },
    error::{ApiError, ErrorFormat, FormattedError},
    upstream::{self, AnthropicHeaders, UpstreamReply},
    App,
};

const HEADER_ENGINE: HeaderName = HeaderName::from_static("x-token-count-engine");

pub async fn openai_handler(
    State(app): State<Arc<App>>,
    RequestPermit(permit, _): RequestPermit<OpenAiFormat>,
    TimedBytes(body, _): TimedBytes<OpenAiFormat>,
) -> Result<Response, FormattedError> {
    let upstream = app
        .openai_upstream
        .as_ref()
        .ok_or_else(|| ApiError::Unavailable.format(ErrorFormat::OpenAi))?;

    let reply = upstream::openai(upstream, body, Arc::new(permit))
        .await
        .map_err(|err| err.format(ErrorFormat::OpenAi))?;
    Ok(passthrough_response(reply))
}

pub async fn grok_handler(
    State(app): State<Arc<App>>,
    RequestPermit(permit, _): RequestPermit<NativeFormat>,
    TimedBytes(body, _): TimedBytes<NativeFormat>,
) -> Result<Response, FormattedError> {
    let upstream = app
        .grok_upstream
        .as_ref()
        .ok_or_else(|| ApiError::Unavailable.format(ErrorFormat::Native))?;
    let reply = upstream::grok(upstream, body, Arc::new(permit))
        .await
        .map_err(|err| err.format(ErrorFormat::Native))?;
    Ok(passthrough_response(reply))
}

pub async fn anthropic_handler(
    State(app): State<Arc<App>>,
    RequestPermit(permit, _): RequestPermit<AnthropicFormat>,
    version: Option<TypedHeader<AnthropicVersion>>,
    beta: Option<TypedHeader<AnthropicBeta>>,
    TimedBytes(body, _): TimedBytes<AnthropicFormat>,
) -> Result<Response, FormattedError> {
    let upstream = app
        .anthropic_upstream
        .as_ref()
        .ok_or_else(|| ApiError::Unavailable.format(ErrorFormat::Anthropic))?;

    let headers = AnthropicHeaders {
        version: version.map(|TypedHeader(AnthropicVersion(value))| value),
        beta: beta.map(|TypedHeader(AnthropicBeta(value))| value),
    };
    let reply = upstream::anthropic(upstream, headers, body, Arc::new(permit))
        .await
        .map_err(|err| err.format(ErrorFormat::Anthropic))?;
    Ok(passthrough_response(reply))
}

fn passthrough_response(reply: UpstreamReply) -> Response {
    let mut response = (reply.status, reply.body).into_response();
    let headers = response.headers_mut();
    if let Ok(value) = HeaderValue::from_str(&reply.content_type) {
        headers.insert(header::CONTENT_TYPE, value);
    }
    headers.insert(HEADER_ENGINE, HeaderValue::from_static("passthrough"));
    response
}
