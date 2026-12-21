use std::{sync::Arc, time::Duration};

use axum::{
    body::to_bytes,
    extract::{Request, State},
    http::{header, HeaderName, HeaderValue, StatusCode},
    response::{IntoResponse, Response},
};
use tokio::task::spawn_blocking;

use crate::{
    error::{ApiError, ErrorFormat, FormattedError},
    App,
};

const UPSTREAM_TIMEOUT: Duration = Duration::from_secs(60);
const HEADER_ENGINE: HeaderName = HeaderName::from_static("x-token-count-engine");

pub async fn openai_handler(
    State(app): State<Arc<App>>,
    request: Request,
) -> Result<Response, FormattedError> {
    let upstream = app
        .openai_upstream
        .as_ref()
        .ok_or_else(|| ApiError::Unavailable.format(ErrorFormat::OpenAi))?;
    let permit = app
        .requests
        .clone()
        .try_acquire_owned()
        .map_err(|_| ApiError::Busy.format(ErrorFormat::OpenAi))?;

    let body = tokio::time::timeout(
        app.body_timeout,
        to_bytes(request.into_body(), app.body_limit_bytes),
    )
    .await
    .map_err(|_| ApiError::Timeout.format(ErrorFormat::OpenAi))?
    .map_err(|_| ApiError::Json(StatusCode::PAYLOAD_TOO_LARGE).format(ErrorFormat::OpenAi))?;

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
    request: Request,
) -> Result<Response, FormattedError> {
    let upstream = app
        .anthropic_upstream
        .as_ref()
        .ok_or_else(|| ApiError::Unavailable.format(ErrorFormat::Anthropic))?;
    let permit = app
        .requests
        .clone()
        .try_acquire_owned()
        .map_err(|_| ApiError::Busy.format(ErrorFormat::Anthropic))?;

    let version = request
        .headers()
        .get("anthropic-version")
        .and_then(|v| v.to_str().ok())
        .map(str::to_owned)
        .or_else(|| upstream.anthropic_version.clone())
        .unwrap_or_else(|| "2023-06-01".into());
    let beta = request
        .headers()
        .get("anthropic-beta")
        .and_then(|v| v.to_str().ok())
        .map(str::to_owned);

    let body = tokio::time::timeout(
        app.body_timeout,
        to_bytes(request.into_body(), app.body_limit_bytes),
    )
    .await
    .map_err(|_| ApiError::Timeout.format(ErrorFormat::Anthropic))?
    .map_err(|_| ApiError::Json(StatusCode::PAYLOAD_TOO_LARGE).format(ErrorFormat::Anthropic))?;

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
