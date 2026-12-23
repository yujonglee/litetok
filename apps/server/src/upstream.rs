use std::{
    sync::{Arc, LazyLock},
    time::Duration,
};

use axum::{body::Bytes, http::StatusCode};
use tokio::{sync::OwnedSemaphorePermit, task::spawn_blocking};

use crate::{error::ApiError, UpstreamConfig};

// Keep each provider call below the Worker's COUNT_TIMEOUT_MS (25 s) and drainMs (30 s).
const TIMEOUT: Duration = Duration::from_secs(20);
pub(crate) const DEFAULT_ANTHROPIC_VERSION: &str = "2023-06-01";

static AGENT: LazyLock<ureq::Agent> = LazyLock::new(|| {
    ureq::Agent::config_builder()
        .user_agent("stopdividingbyfour-server")
        .http_status_as_error(false)
        // ureq strips Authorization on redirects but forwards x-api-key and x-goog-api-key.
        .max_redirects(0)
        .timeout_global(Some(TIMEOUT))
        .build()
        .into()
});

pub struct UpstreamReply {
    pub status: StatusCode,
    pub content_type: String,
    pub body: Vec<u8>,
}

/// The `anthropic-version` and `anthropic-beta` headers of the caller.
#[derive(Clone, Default)]
pub struct AnthropicHeaders {
    pub version: Option<String>,
    pub beta: Option<String>,
}

pub async fn responses(
    upstream: &UpstreamConfig,
    body: Bytes,
    permit: Arc<OwnedSemaphorePermit>,
) -> Result<UpstreamReply, ApiError> {
    let headers = vec![("Authorization", format!("Bearer {}", upstream.api_key))];
    send(
        upstream,
        "/v1/responses/input_tokens",
        headers,
        body,
        permit,
    )
    .await
}

pub async fn grok(
    upstream: &UpstreamConfig,
    body: Bytes,
    permit: Arc<OwnedSemaphorePermit>,
) -> Result<UpstreamReply, ApiError> {
    let headers = vec![("Authorization", format!("Bearer {}", upstream.api_key))];
    send(upstream, "/v1/tokenize-text", headers, body, permit).await
}

pub async fn anthropic(
    upstream: &UpstreamConfig,
    caller: AnthropicHeaders,
    body: Bytes,
    permit: Arc<OwnedSemaphorePermit>,
) -> Result<UpstreamReply, ApiError> {
    let version = caller
        .version
        .or_else(|| upstream.anthropic_version.clone())
        .unwrap_or_else(|| DEFAULT_ANTHROPIC_VERSION.into());
    let mut headers = vec![
        ("x-api-key", upstream.api_key.clone()),
        ("anthropic-version", version),
    ];
    if let Some(beta) = caller.beta {
        headers.push(("anthropic-beta", beta));
    }
    send(upstream, "/v1/messages/count_tokens", headers, body, permit).await
}

pub async fn gemini(
    upstream: &UpstreamConfig,
    version: &str,
    model: &str,
    body: Bytes,
    permit: Arc<OwnedSemaphorePermit>,
) -> Result<UpstreamReply, ApiError> {
    // Both decoded route parameters and custom catalog IDs must be a single path segment.
    if model.is_empty()
        || !model
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'))
    {
        return Err(ApiError::InvalidRequest("invalid Gemini model ID".into()));
    }
    let path = format!("/{version}/models/{model}:countTokens");
    let headers = vec![("x-goog-api-key", upstream.api_key.clone())];
    send(upstream, &path, headers, body, permit).await
}

async fn send(
    upstream: &UpstreamConfig,
    path: &str,
    headers: Vec<(&'static str, String)>,
    body: Bytes,
    permit: Arc<OwnedSemaphorePermit>,
) -> Result<UpstreamReply, ApiError> {
    let url = format!("{}{path}", upstream.base_url.trim_end_matches('/'));
    spawn_blocking(move || {
        let _permit = permit;
        post_json(&url, &headers, &body)
    })
    .await
    .map_err(|_| ApiError::Internal)?
    .map_err(|err| match err {
        ureq::Error::BodyExceedsLimit(limit) => ApiError::ProviderResponseTooLarge(limit),
        _ => {
            eprintln!("Request to {path} failed: {err}");
            ApiError::ProviderUnavailable
        }
    })
}

fn post_json(
    url: &str,
    headers: &[(&'static str, String)],
    body: &[u8],
) -> Result<UpstreamReply, ureq::Error> {
    let mut request = AGENT.post(url).header("Content-Type", "application/json");
    for (name, value) in headers {
        request = request.header(*name, value);
    }
    let mut response = request.send(body)?;
    let status =
        StatusCode::from_u16(response.status().as_u16()).unwrap_or(StatusCode::BAD_GATEWAY);
    let content_type = response
        .headers()
        .get("content-type")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("application/json")
        .to_owned();
    let body = response
        .body_mut()
        .with_config()
        .limit(16 << 20)
        .read_to_vec()?;
    Ok(UpstreamReply {
        status,
        content_type,
        body,
    })
}
