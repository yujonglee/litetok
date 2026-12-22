use std::sync::Arc;

use axum::{
    extract::{Path, State},
    http::{header, HeaderName, HeaderValue, StatusCode},
    response::{IntoResponse, Response},
    Extension,
};
use axum_extra::TypedHeader;

use crate::{
    api::extract::{
        AnthropicBeta, AnthropicFormat, AnthropicVersion, GeminiFormat, NativeFormat, OpenAiFormat,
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

pub async fn gemini_handler(
    State(app): State<Arc<App>>,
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
    if model.is_empty()
        || !model
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'))
    {
        return Err(
            ApiError::InvalidRequest("invalid Gemini model ID".into()).format(ErrorFormat::Gemini)
        );
    }
    let upstream = app
        .gemini_upstream
        .as_ref()
        .ok_or_else(|| ApiError::ProviderUnavailable.format(ErrorFormat::Gemini))?;
    let reply = upstream::gemini(upstream, version, model, body, Arc::new(permit))
        .await
        .map_err(|_| ApiError::ProviderUnavailable.format(ErrorFormat::Gemini))?;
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
