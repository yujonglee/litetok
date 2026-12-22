use std::{borrow::Cow, marker::PhantomData, str::FromStr, sync::Arc};

use axum::{
    body::{Body, Bytes},
    extract::{FromRequest, FromRequestParts, Query, Request},
    http::{request::Parts, HeaderName, HeaderValue},
    Json,
};
use axum_extra::{typed_header::TypedHeaderRejectionReason, TypedHeader};
use headers::{Error as HeaderError, Header};
use serde::{de::DeserializeOwned, Deserialize};
use tokio::sync::OwnedSemaphorePermit;

use crate::{
    engines::Mode,
    error::{ApiError, ErrorFormat, FormattedError},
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

static ANTHROPIC_VERSION_HEADER: HeaderName = HeaderName::from_static("anthropic-version");
static ANTHROPIC_BETA_HEADER: HeaderName = HeaderName::from_static("anthropic-beta");
static TOKEN_COUNT_MODE_HEADER: HeaderName = HeaderName::from_static("x-token-count-mode");

pub struct AnthropicVersion(pub String);

impl Header for AnthropicVersion {
    fn name() -> &'static HeaderName {
        &ANTHROPIC_VERSION_HEADER
    }

    fn decode<'i, I>(values: &mut I) -> Result<Self, HeaderError>
    where
        I: Iterator<Item = &'i HeaderValue>,
    {
        let value = values.next().ok_or_else(HeaderError::invalid)?;
        let raw = value.to_str().map_err(|_| HeaderError::invalid())?.trim();
        if raw.is_empty() {
            return Err(HeaderError::invalid());
        }
        Ok(Self(raw.to_owned()))
    }

    fn encode<E>(&self, values: &mut E)
    where
        E: Extend<HeaderValue>,
    {
        if let Ok(value) = HeaderValue::from_str(&self.0) {
            values.extend(std::iter::once(value));
        }
    }
}

pub struct AnthropicBeta(pub String);

impl Header for AnthropicBeta {
    fn name() -> &'static HeaderName {
        &ANTHROPIC_BETA_HEADER
    }

    fn decode<'i, I>(values: &mut I) -> Result<Self, HeaderError>
    where
        I: Iterator<Item = &'i HeaderValue>,
    {
        let value = values.next().ok_or_else(HeaderError::invalid)?;
        let raw = value.to_str().map_err(|_| HeaderError::invalid())?.trim();
        if raw.is_empty() {
            return Err(HeaderError::invalid());
        }
        Ok(Self(raw.to_owned()))
    }

    fn encode<E>(&self, values: &mut E)
    where
        E: Extend<HeaderValue>,
    {
        if let Ok(value) = HeaderValue::from_str(&self.0) {
            values.extend(std::iter::once(value));
        }
    }
}

pub struct TokenCountModeHeader(pub Mode);

impl Header for TokenCountModeHeader {
    fn name() -> &'static HeaderName {
        &TOKEN_COUNT_MODE_HEADER
    }

    fn decode<'i, I>(values: &mut I) -> Result<Self, HeaderError>
    where
        I: Iterator<Item = &'i HeaderValue>,
    {
        let value = values.next().ok_or_else(HeaderError::invalid)?;
        let raw = value.to_str().map_err(|_| HeaderError::invalid())?.trim();
        Mode::from_str(raw)
            .map(Self)
            .map_err(|_| HeaderError::invalid())
    }

    fn encode<E>(&self, values: &mut E)
    where
        E: Extend<HeaderValue>,
    {
        values.extend(std::iter::once(HeaderValue::from_static(self.0.into())));
    }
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

#[derive(Deserialize)]
struct ModeQuery {
    mode: Option<Mode>,
}

/// Extracts an optional `?mode=...` query parameter or `x-token-count-mode` typed header.
pub struct ModeOverride<F>(pub Mode, pub PhantomData<F>);

impl<S: Send + Sync, F: Format + Send> FromRequestParts<S> for ModeOverride<F> {
    type Rejection = FormattedError;

    async fn from_request_parts(parts: &mut Parts, state: &S) -> Result<Self, Self::Rejection> {
        let Query(query) = Query::<ModeQuery>::from_request_parts(parts, state)
            .await
            .map_err(|_| {
                ApiError::InvalidRequest(Cow::Borrowed("invalid mode parameter")).format(F::FORMAT)
            })?;
        if let Some(mode) = query.mode {
            return Ok(Self(mode, PhantomData));
        }

        match TypedHeader::<TokenCountModeHeader>::from_request_parts(parts, state).await {
            Ok(TypedHeader(TokenCountModeHeader(mode))) => Ok(Self(mode, PhantomData)),
            Err(err) if matches!(err.reason(), TypedHeaderRejectionReason::Missing) => {
                Ok(Self(Mode::Auto, PhantomData))
            }
            Err(_) => Err(
                ApiError::InvalidRequest(Cow::Borrowed("invalid mode header")).format(F::FORMAT),
            ),
        }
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
        let Json(payload) = body.map_err(|err| ApiError::Json(err.status()).format(F::FORMAT))?;
        Ok(Self(payload, PhantomData))
    }
}

/// Like [`TimedJson`], and keeps the bytes the body was read from.
pub struct TimedRawJson<T, F> {
    pub body: T,
    pub raw: Bytes,
    pub format: PhantomData<F>,
}

impl<T, F> FromRequest<Arc<App>> for TimedRawJson<T, F>
where
    T: DeserializeOwned + Send,
    F: Format + Send,
{
    type Rejection = FormattedError;

    async fn from_request(req: Request, state: &Arc<App>) -> Result<Self, Self::Rejection> {
        let (parts, body) = req.into_parts();
        let req = Request::from_parts(parts.clone(), body);
        let TimedBytes(raw, format) = TimedBytes::<F>::from_request(req, state).await?;
        let req = Request::from_parts(parts, Body::from(raw.clone()));
        let TimedJson(body, _) = TimedJson::<T, F>::from_request(req, state).await?;
        Ok(Self { body, raw, format })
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
        let bytes = body.map_err(|err| ApiError::Json(err.status()).format(F::FORMAT))?;
        Ok(Self(bytes, PhantomData))
    }
}
