use std::{sync::Arc, time::Duration};

use axum::{
    extract::State,
    http::{header, HeaderName, HeaderValue, StatusCode},
    response::{IntoResponse, Response},
};
use axum_extra::TypedHeader;
use tokio::task::spawn_blocking;

use crate::{
    api::extract::{
        AnthropicBeta, AnthropicFormat, AnthropicVersion, OpenAiFormat, RequestPermit, TimedBytes,
    },
    error::{ApiError, ErrorFormat, FormattedError},
    App,
};

const UPSTREAM_TIMEOUT: Duration = Duration::from_secs(60);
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

    let url = format!(
        "{}/v1/responses/input_tokens",
        upstream.base_url.trim_end_matches('/')
    );
    let auth = format!("Bearer {}", upstream.api_key);

    let (status, content_type, bytes) = spawn_blocking(move || {
        let _permit = permit;
        forward_json(&url, &[("Authorization", &auth)], &body)
    })
    .await
    .map_err(|_| ApiError::Internal.format(ErrorFormat::OpenAi))?
    .map_err(|err| {
        eprintln!("OpenAI passthrough failed: {err}");
        ApiError::Unavailable.format(ErrorFormat::OpenAi)
    })?;

    Ok(passthrough_response(status, content_type, bytes))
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

    let version = version
        .map(|TypedHeader(AnthropicVersion(value))| value)
        .or_else(|| upstream.anthropic_version.clone())
        .unwrap_or_else(|| "2023-06-01".into());
    let beta = beta.map(|TypedHeader(AnthropicBeta(value))| value);

    let url = format!(
        "{}/v1/messages/count_tokens",
        upstream.base_url.trim_end_matches('/')
    );
    let api_key = upstream.api_key.clone();

    let (status, content_type, bytes) = spawn_blocking(move || {
        let _permit = permit;
        let mut headers = vec![
            ("x-api-key", api_key.as_str()),
            ("anthropic-version", &version),
        ];
        if let Some(beta) = beta.as_deref() {
            headers.push(("anthropic-beta", beta));
        }
        forward_json(&url, &headers, &body)
    })
    .await
    .map_err(|_| ApiError::Internal.format(ErrorFormat::Anthropic))?
    .map_err(|err| {
        eprintln!("Anthropic passthrough failed: {err}");
        ApiError::Unavailable.format(ErrorFormat::Anthropic)
    })?;

    Ok(passthrough_response(status, content_type, bytes))
}

fn forward_json(
    url: &str,
    headers: &[(&str, &str)],
    body: &[u8],
) -> Result<(StatusCode, String, Vec<u8>), ureq::Error> {
    let mut request = ureq::post(url)
        .header("Content-Type", "application/json")
        .header("User-Agent", "stopdividingbyfour-server")
        .config()
        .http_status_as_error(false)
        .timeout_global(Some(UPSTREAM_TIMEOUT))
        .build();
    for &(name, value) in headers {
        request = request.header(name, value);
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
    let bytes = response
        .body_mut()
        .with_config()
        .limit(16 << 20)
        .read_to_vec()?;
    Ok((status, content_type, bytes))
}

fn passthrough_response(status: StatusCode, content_type: String, bytes: Vec<u8>) -> Response {
    let mut response = (status, bytes).into_response();
    let headers = response.headers_mut();
    if let Ok(value) = HeaderValue::from_str(&content_type) {
        headers.insert(header::CONTENT_TYPE, value);
    }
    headers.insert(HEADER_ENGINE, HeaderValue::from_static("passthrough"));
    response
}
