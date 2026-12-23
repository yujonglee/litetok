use std::borrow::Cow;

use axum::{
    http::StatusCode,
    response::{IntoResponse, Response},
    Json,
};
use serde::Serialize;

#[derive(Clone, Copy)]
pub enum ErrorFormat {
    Native,
    OpenAi,
    Anthropic,
    Gemini,
}

#[derive(Clone)]
pub enum ApiError {
    Body(StatusCode),
    InvalidRequest(Cow<'static, str>),
    UnsupportedContent(Cow<'static, str>),
    Unknown,
    Unsupported,
    Unavailable,
    ProviderUnavailable,
    ProviderResponseTooLarge(u64),
    Uncalibrated,
    Busy,
    Timeout,
    Internal,
}

impl ApiError {
    pub fn format(self, format: ErrorFormat) -> FormattedError {
        FormattedError(format, self)
    }

    fn details(&self) -> (StatusCode, &'static str, &'static str, Cow<'static, str>) {
        match self {
            Self::Body(StatusCode::PAYLOAD_TOO_LARGE) => (
                StatusCode::PAYLOAD_TOO_LARGE,
                "request_too_large",
                "request_too_large",
                Cow::Borrowed("request body is too large"),
            ),
            Self::Body(StatusCode::UNSUPPORTED_MEDIA_TYPE) => (
                StatusCode::UNSUPPORTED_MEDIA_TYPE,
                "invalid_request_error",
                "unsupported_media_type",
                Cow::Borrowed("expected application/json"),
            ),
            Self::Body(status) => (
                *status,
                "invalid_request_error",
                "invalid_json",
                Cow::Borrowed("invalid JSON request"),
            ),
            Self::InvalidRequest(msg) => (
                StatusCode::BAD_REQUEST,
                "invalid_request_error",
                "invalid_request",
                msg.clone(),
            ),
            Self::UnsupportedContent(msg) => (
                StatusCode::UNPROCESSABLE_ENTITY,
                "invalid_request_error",
                "unsupported_content",
                msg.clone(),
            ),
            Self::Unknown => (
                StatusCode::NOT_FOUND,
                "not_found_error",
                "model_not_found",
                Cow::Borrowed("unknown model or tokenizer"),
            ),
            Self::Unsupported => (
                StatusCode::UNPROCESSABLE_ENTITY,
                "invalid_request_error",
                "mode_unavailable",
                Cow::Borrowed("mode unavailable for this tokenizer"),
            ),
            Self::Unavailable => (
                StatusCode::SERVICE_UNAVAILABLE,
                "api_error",
                "tokenizer_unavailable",
                Cow::Borrowed("could not load tokenizer"),
            ),
            Self::ProviderUnavailable => (
                StatusCode::SERVICE_UNAVAILABLE,
                "api_error",
                "provider_unavailable",
                Cow::Borrowed("the provider could not count the request"),
            ),
            Self::ProviderResponseTooLarge(limit) => (
                StatusCode::BAD_GATEWAY,
                "api_error",
                "provider_response_too_large",
                format!("provider response exceeds {limit} bytes").into(),
            ),
            Self::Uncalibrated => (
                StatusCode::UNPROCESSABLE_ENTITY,
                "invalid_request_error",
                "overhead_unknown",
                Cow::Borrowed("text alone cannot be counted for this model, only messages"),
            ),
            Self::Busy => (
                StatusCode::SERVICE_UNAVAILABLE,
                "overloaded_error",
                "server_busy",
                Cow::Borrowed("server busy"),
            ),
            Self::Timeout => (
                StatusCode::REQUEST_TIMEOUT,
                "timeout_error",
                "request_timeout",
                Cow::Borrowed("request body timed out"),
            ),
            Self::Internal => (
                StatusCode::INTERNAL_SERVER_ERROR,
                "api_error",
                "internal_error",
                Cow::Borrowed("token counting failed"),
            ),
        }
    }
}

pub struct FormattedError(pub ErrorFormat, pub ApiError);

impl IntoResponse for FormattedError {
    fn into_response(self) -> Response {
        let (status, kind, code, message) = self.1.details();
        match self.0 {
            ErrorFormat::Native => {
                #[derive(Serialize)]
                struct Body {
                    error: Cow<'static, str>,
                }
                (status, Json(Body { error: message })).into_response()
            }
            ErrorFormat::OpenAi => {
                #[derive(Serialize)]
                struct Inner {
                    message: Cow<'static, str>,
                    #[serde(rename = "type")]
                    kind: &'static str,
                    code: &'static str,
                }
                #[derive(Serialize)]
                struct Body {
                    error: Inner,
                }
                (
                    status,
                    Json(Body {
                        error: Inner {
                            message,
                            kind,
                            code,
                        },
                    }),
                )
                    .into_response()
            }
            ErrorFormat::Gemini => {
                let reason = match status {
                    StatusCode::BAD_REQUEST => "INVALID_ARGUMENT",
                    StatusCode::NOT_FOUND => "NOT_FOUND",
                    StatusCode::PAYLOAD_TOO_LARGE => "RESOURCE_EXHAUSTED",
                    StatusCode::REQUEST_TIMEOUT => "DEADLINE_EXCEEDED",
                    StatusCode::SERVICE_UNAVAILABLE => "UNAVAILABLE",
                    _ => "INTERNAL",
                };
                let body = serde_json::json!({
                    "error": {"code": status.as_u16(), "message": message, "status": reason}
                });
                (status, Json(body)).into_response()
            }
            ErrorFormat::Anthropic => {
                #[derive(Serialize)]
                struct Inner {
                    #[serde(rename = "type")]
                    kind: &'static str,
                    message: Cow<'static, str>,
                }
                #[derive(Serialize)]
                struct Body {
                    #[serde(rename = "type")]
                    envelope: &'static str,
                    error: Inner,
                }
                (
                    status,
                    Json(Body {
                        envelope: "error",
                        error: Inner { kind, message },
                    }),
                )
                    .into_response()
            }
        }
    }
}
