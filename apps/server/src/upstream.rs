use std::{
    io::{self, Read},
    sync::{Arc, LazyLock},
    time::Duration,
};

use axum::{
    body::{Body, Bytes},
    http::{header, HeaderValue, StatusCode},
};
use futures_util::stream;
use tokio::{
    runtime::Handle,
    sync::{mpsc, OwnedSemaphorePermit},
    task::spawn_blocking,
    time::{timeout_at, Instant},
};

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
    pub content_type: HeaderValue,
    body: ureq::Body,
    permit: Arc<OwnedSemaphorePermit>,
    deadline: Instant,
}

impl UpstreamReply {
    /// Internal counts and provider errors must be available in full before replying.
    pub async fn buffered(self) -> Result<Vec<u8>, ApiError> {
        spawn_blocking(move || {
            let _permit = self.permit;
            self.body.into_with_config().limit(16 << 20).read_to_vec()
        })
        .await
        .map_err(|_| ApiError::Internal)?
        .map_err(|err| {
            eprintln!("Reading provider response failed: {err}");
            ApiError::ProviderUnavailable
        })
    }

    pub fn stream(self) -> Body {
        let (sender, receiver) = mpsc::channel(1);
        let pump = spawn_blocking(move || -> io::Result<()> {
            let _permit = self.permit;
            let mut reader = self.body.into_reader();
            let mut buffer = [0; 32 * 1024];
            let runtime = Handle::current();
            loop {
                // Reserve before reading. A slow client must not hold a provider slot
                // beyond the original deadline, even if the body is never polled.
                let Ok(slot) = runtime.block_on(timeout_at(self.deadline, sender.reserve()))?
                else {
                    return Ok(());
                };
                if Instant::now() >= self.deadline {
                    return Err(io::ErrorKind::TimedOut.into());
                }
                let n = reader.read(&mut buffer)?;
                if n == 0 {
                    return Ok(());
                }
                slot.send(Bytes::copy_from_slice(&buffer[..n]));
            }
        });

        // A disconnected sender can also mean a read error or timeout. Never turn a
        // truncated upstream response into a successful EOF.
        Body::from_stream(stream::try_unfold(
            (receiver, pump),
            |(mut receiver, pump)| async move {
                if let Some(chunk) = receiver.recv().await {
                    return Ok(Some((chunk, (receiver, pump))));
                }
                pump.await??;
                Ok::<_, io::Error>(None)
            },
        ))
    }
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
    spawn_blocking(move || post_json(&url, &headers, &body, permit))
        .await
        .map_err(|_| ApiError::Internal)?
        .map_err(|err| {
            eprintln!("Request to {path} failed: {err}");
            ApiError::ProviderUnavailable
        })
}

fn post_json(
    url: &str,
    headers: &[(&'static str, String)],
    body: &[u8],
    permit: Arc<OwnedSemaphorePermit>,
) -> Result<UpstreamReply, ureq::Error> {
    let mut request = AGENT.post(url).header("Content-Type", "application/json");
    for (name, value) in headers {
        request = request.header(*name, value);
    }
    let deadline = Instant::now() + TIMEOUT;
    let response = request.send(body)?;
    let content_type = response
        .headers()
        .get(header::CONTENT_TYPE)
        .cloned()
        .unwrap_or_else(|| HeaderValue::from_static("application/json"));
    Ok(UpstreamReply {
        status: response.status(),
        content_type,
        body: response.into_body(),
        permit,
        deadline,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::body::to_bytes;
    use tokio::{sync::Semaphore, time::timeout};

    #[tokio::test]
    async fn unpolled_body_releases_permit_at_deadline_and_reports_truncation() {
        let slots = Arc::new(Semaphore::new(1));
        let reply = UpstreamReply {
            status: StatusCode::OK,
            content_type: HeaderValue::from_static("application/json"),
            body: ureq::Body::builder().data(vec![0; 64 * 1024]),
            permit: Arc::new(slots.clone().try_acquire_owned().unwrap()),
            deadline: Instant::now() + Duration::from_millis(50),
        };
        let body = reply.stream();
        let _slot = timeout(Duration::from_secs(2), slots.acquire())
            .await
            .unwrap()
            .unwrap();
        assert!(to_bytes(body, 64 * 1024).await.is_err());
    }
}
