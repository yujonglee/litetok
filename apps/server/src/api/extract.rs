use std::{marker::PhantomData, sync::Arc};

use axum::{
    body::Bytes,
    extract::{FromRequest, FromRequestParts, Query, Request},
    http::request::Parts,
    Json,
};
use serde::{de::DeserializeOwned, Deserialize};
use tokio::sync::OwnedSemaphorePermit;

use crate::{
    error::{ApiError, ErrorFormat, FormattedError},
    upstream::AnthropicHeaders,
    App,
};

pub trait Format {
    const FORMAT: ErrorFormat;
}

pub struct NativeFormat;
impl Format for NativeFormat {
    const FORMAT: ErrorFormat = ErrorFormat::Native;
}

pub struct OpenAiFormat;
impl Format for OpenAiFormat {
    const FORMAT: ErrorFormat = ErrorFormat::OpenAi;
}

pub struct AnthropicFormat;
impl Format for AnthropicFormat {
    const FORMAT: ErrorFormat = ErrorFormat::Anthropic;
}

pub struct GeminiFormat;
impl Format for GeminiFormat {
    const FORMAT: ErrorFormat = ErrorFormat::Gemini;
}

impl<S: Send + Sync> FromRequestParts<S> for AnthropicHeaders {
    type Rejection = FormattedError;

    async fn from_request_parts(parts: &mut Parts, _: &S) -> Result<Self, Self::Rejection> {
        Ok(Self {
            version: anthropic_header(parts, "anthropic-version")?,
            beta: anthropic_header(parts, "anthropic-beta")?,
        })
    }
}

fn anthropic_header(parts: &Parts, name: &'static str) -> Result<Option<String>, FormattedError> {
    let mut header = None;
    for value in parts.headers.get_all(name) {
        let value = value
            .to_str()
            .ok()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .ok_or_else(|| {
                ApiError::InvalidRequest(format!("invalid {name} header").into())
                    .format(ErrorFormat::Anthropic)
            })?;
        match &mut header {
            None => header = Some(value.to_owned()),
            Some(betas) if name == "anthropic-beta" => {
                betas.push(',');
                betas.push_str(value);
            }
            Some(_) => {}
        }
    }
    Ok(header)
}

/// Acquires a request concurrency permit during part extraction, before any body is buffered.
pub struct RequestPermit<F>(pub OwnedSemaphorePermit, pub PhantomData<F>);

impl<F: Format + Send> FromRequestParts<Arc<App>> for RequestPermit<F> {
    type Rejection = FormattedError;

    async fn from_request_parts(
        _parts: &mut Parts,
        state: &Arc<App>,
    ) -> Result<Self, Self::Rejection> {
        let permit = state
            .requests
            .clone()
            .try_acquire_owned()
            .map_err(|_| ApiError::Busy.format(F::FORMAT))?;
        Ok(Self(permit, PhantomData))
    }
}

// Reject retired overrides so callers cannot mistake estimates for exact counts.
#[derive(Deserialize)]
struct CountQuery {
    mode: Option<String>,
}

pub struct EstimateOnly<F>(PhantomData<F>);

impl<S: Send + Sync, F: Format + Send> FromRequestParts<S> for EstimateOnly<F> {
    type Rejection = FormattedError;

    async fn from_request_parts(parts: &mut Parts, state: &S) -> Result<Self, Self::Rejection> {
        let invalid = || {
            ApiError::InvalidRequest("counting routes only provide estimates, omit mode".into())
                .format(F::FORMAT)
        };
        let Query(query) = Query::<CountQuery>::from_request_parts(parts, state)
            .await
            .map_err(|_| invalid())?;
        if query.mode.is_some() || parts.headers.contains_key("x-token-count-mode") {
            return Err(invalid());
        }
        Ok(Self(PhantomData))
    }
}

/// Reads and deserializes a JSON request body within the server's configured read timeout.
pub struct TimedJson<T, F>(pub T, pub PhantomData<F>);

impl<T, F> FromRequest<Arc<App>> for TimedJson<T, F>
where
    T: DeserializeOwned + Send,
    F: Format + Send,
{
    type Rejection = FormattedError;

    async fn from_request(req: Request, state: &Arc<App>) -> Result<Self, Self::Rejection> {
        let body = tokio::time::timeout(state.body_timeout, Json::<T>::from_request(req, &()))
            .await
            .map_err(|_| ApiError::Timeout.format(F::FORMAT))?;
        let Json(payload) = body.map_err(|err| ApiError::Body(err.status()).format(F::FORMAT))?;
        Ok(Self(payload, PhantomData))
    }
}

/// Reads raw request body bytes within the server's configured body limit and read timeout.
pub struct TimedBytes<F>(pub Bytes, pub PhantomData<F>);

impl<F: Format + Send> FromRequest<Arc<App>> for TimedBytes<F> {
    type Rejection = FormattedError;

    async fn from_request(req: Request, state: &Arc<App>) -> Result<Self, Self::Rejection> {
        let body = tokio::time::timeout(state.body_timeout, Bytes::from_request(req, &()))
            .await
            .map_err(|_| ApiError::Timeout.format(F::FORMAT))?;
        let bytes = body.map_err(|err| ApiError::Body(err.status()).format(F::FORMAT))?;
        Ok(Self(bytes, PhantomData))
    }
}
