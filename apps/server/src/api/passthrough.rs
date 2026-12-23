use std::sync::Arc;

use axum::{
    body::Body,
    extract::Path,
    http::{header, HeaderValue, StatusCode},
    response::{IntoResponse, Response},
    routing::post,
    Extension, Router,
};

use super::HEADER_ENGINE;
use crate::{
    api::extract::{
        AnthropicFormat, GeminiFormat, NativeFormat, OpenAiFormat, RequestPermit, TimedBytes,
    },
    error::{ApiError, ErrorFormat, FormattedError},
    upstream::{self, AnthropicHeaders, UpstreamReply},
    App, UpstreamConfig, Upstreams,
};

pub(super) fn routes(upstreams: &Upstreams) -> Router<Arc<App>> {
    let mut routes = Router::new();
    for (path, upstream) in [
        ("/v1/passthrough/responses/input_tokens", &upstreams.openai),
        (
            "/v1/passthrough/mistral/responses/input_tokens",
            &upstreams.mistral,
        ),
    ] {
        if let Some(upstream) = upstream {
            routes = routes.route(
                path,
                post(responses_handler).layer(Extension(Arc::new(upstream.clone()))),
            );
        }
    }
    for (operation, upstream) in [
        ("tokenize-text", &upstreams.grok),
        ("tokenize", &upstreams.cohere),
    ] {
        if let Some(upstream) = upstream {
            routes = routes.route(
                &format!("/v1/passthrough/{operation}"),
                post(tokenize_handler)
                    .route_layer(Extension(format!("/v1/{operation}")))
                    .layer(Extension(Arc::new(upstream.clone()))),
            );
        }
    }
    if let Some(upstream) = &upstreams.anthropic {
        routes = routes.route(
            "/v1/passthrough/messages/count_tokens",
            post(anthropic_handler).layer(Extension(Arc::new(upstream.clone()))),
        );
    }

    if let Some(upstream) = &upstreams.gemini {
        let upstream = Arc::new(upstream.clone());
        for version in ["v1", "v1beta"] {
            routes = routes.route(
                &format!("/{version}/passthrough/models/{{operation}}"),
                post(gemini_handler)
                    .route_layer(Extension(version))
                    .layer(Extension(upstream.clone())),
            );
        }
    }

    routes
}

async fn responses_handler(
    Extension(upstream): Extension<Arc<UpstreamConfig>>,
    RequestPermit(permit, _): RequestPermit<OpenAiFormat>,
    TimedBytes(body, _): TimedBytes<OpenAiFormat>,
) -> Result<Response, FormattedError> {
    let reply = upstream::responses(&upstream, body, Arc::new(permit)).await;
    passthrough_response(reply, ErrorFormat::OpenAi).await
}

async fn tokenize_handler(
    Extension(path): Extension<String>,
    Extension(upstream): Extension<Arc<UpstreamConfig>>,
    RequestPermit(permit, _): RequestPermit<NativeFormat>,
    TimedBytes(body, _): TimedBytes<NativeFormat>,
) -> Result<Response, FormattedError> {
    let reply = upstream::tokenize(&path, &upstream, body, Arc::new(permit)).await;
    passthrough_response(reply, ErrorFormat::Native).await
}

async fn anthropic_handler(
    Extension(upstream): Extension<Arc<UpstreamConfig>>,
    RequestPermit(permit, _): RequestPermit<AnthropicFormat>,
    headers: AnthropicHeaders,
    TimedBytes(body, _): TimedBytes<AnthropicFormat>,
) -> Result<Response, FormattedError> {
    let reply = upstream::anthropic(&upstream, headers, body, Arc::new(permit)).await;
    passthrough_response(reply, ErrorFormat::Anthropic).await
}

async fn gemini_handler(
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
