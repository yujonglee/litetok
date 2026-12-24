mod common;

use axum::{
    body::Body,
    http::{Request, StatusCode},
    Router,
};
use common::{post_json, record, serve, upstream, Requests};
use rstest::{fixture, rstest};
use serde_json::json;
use std::sync::Arc;
use stopdividingbyfour_registry::ModelCatalog;
use stopdividingbyfour_server::{router, Upstreams};

const BODY_LIMIT: usize = 2 * 1024 * 1024;

struct Server {
    app: Router,
    requests: Requests,
}

#[fixture]
async fn server() -> Server {
    let requests = Requests::default();
    let mock = Router::new().fallback_service(record(&requests, |_| {
        (StatusCode::OK, json!({"input_tokens":20}))
    }));
    let base = serve(mock).await;
    let mut app = common::app(ModelCatalog::read(ModelCatalog::bundled_dir()).unwrap());
    let target = Some(upstream(&base, "test-key"));
    app.upstreams = Upstreams {
        openai: target.clone(),
        anthropic: target.clone(),
        gemini: target.clone(),
        mistral: target.clone(),
        cohere: target.clone(),
        grok: target,
    };
    Server {
        app: router(Arc::new(app)),
        requests,
    }
}

#[rstest]
#[tokio::test]
async fn only_explicit_passthrough_can_forward(#[future(awt)] server: Server) {
    let chat = json!({"model":"claude-sonnet-5-5","messages":[{"role":"user","content":"Hello"}]});
    let gemini = json!({"contents":[{"parts":[{"text":"Hello"}]}]});
    let responses = json!({"model":"gpt-4o","input":"Hello"});
    for (path, body) in [
        ("/count", json!({"model":"gemini-4-carbon","text":"Hello"})),
        ("/v1/chat/completions/input_tokens", chat.clone()),
        ("/v1/messages/count_tokens", chat),
        ("/v1/responses/input_tokens", responses.clone()),
        (
            "/v1/responses/input_tokens",
            json!({"model":"codestral-latest","input":"Hello"}),
        ),
        ("/v1/models/gemini-4-carbon:countTokens", gemini.clone()),
        ("/v1beta/models/gemini-4-carbon:countTokens", gemini),
    ] {
        let (status, headers, reply) = post_json(&server.app, path, body.clone(), &[]).await;
        assert_eq!(status, StatusCode::OK, "{path} {reply}");
        assert_eq!(headers["x-token-count-engine"], "estimate");
        assert!(!headers.contains_key("x-token-count-mode"));
        let (status, _, _) = post_json(
            &server.app,
            &format!("{path}?mode=exact"),
            body.clone(),
            &[],
        )
        .await;
        assert_eq!(status, StatusCode::BAD_REQUEST);
        let (status, _, _) =
            post_json(&server.app, path, body, &[("x-token-count-mode", "auto")]).await;
        assert_eq!(status, StatusCode::BAD_REQUEST);
    }
    assert!(server.requests.lock().unwrap().is_empty());
    let (status, _, _) = post_json(
        &server.app,
        "/v1/passthrough/responses/input_tokens",
        responses,
        &[],
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(server.requests.lock().unwrap().len(), 1);
}

#[rstest]
#[case::passthrough("/v1/passthrough/messages/count_tokens")]
#[tokio::test]
async fn invalid_anthropic_headers_are_reported_before_body_errors(
    #[future(awt)] server: Server,
    #[case] path: &str,
) {
    for (name, value) in [
        ("anthropic-version", b"".as_slice()),
        ("anthropic-beta", b"\xff"),
    ] {
        let request = Request::post(path)
            .header("anthropic-beta", "a")
            .header(name, value)
            .body(Body::empty())
            .unwrap();
        let (status, _, body) = common::post(&server.app, request).await;
        assert_eq!(status, StatusCode::BAD_REQUEST);
        assert_eq!(
            body,
            json!({"type": "error", "error": {
                "type": "invalid_request_error",
                "message": format!("invalid {name} header")
            }})
        );
    }
    assert!(server.requests.lock().unwrap().is_empty());
}

#[rstest]
#[case::json("/v1/chat/completions/input_tokens")]
#[case::passthrough("/v1/passthrough/responses/input_tokens")]
#[tokio::test]
async fn oversized_bodies_return_a_size_error(#[future(awt)] server: Server, #[case] path: &str) {
    let body = json!({"model": "a".repeat(BODY_LIMIT)});
    let (status, _, reply) = post_json(&server.app, path, body, &[]).await;
    assert_eq!(status, StatusCode::PAYLOAD_TOO_LARGE);
    assert_eq!(
        reply,
        json!({"error": {
            "type": "request_too_large",
            "code": "request_too_large",
            "message": "request body is too large"
        }})
    );
    assert!(server.requests.lock().unwrap().is_empty());
}

#[rstest]
#[tokio::test]
async fn a_body_in_another_providers_format_is_not_forwarded(#[future(awt)] server: Server) {
    let mistral =
        json!({"model": "codestral-2508", "messages": [{"role": "user", "content": "hi"}]});
    let body = json!({"model": "claude-api", "input": "hi"});
    let chat = json!({"model": "gpt-api", "messages": [{"role": "user", "content": "hi"}]});
    for (path, request) in [
        ("/v1/messages/count_tokens", mistral),
        ("/v1/responses/input_tokens", body),
        ("/v1/chat/completions/input_tokens", chat),
    ] {
        let (status, headers, reply) = post_json(&server.app, path, request, &[]).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(headers["x-token-count-engine"], "estimate");
        assert!(reply["input_tokens"].as_u64().unwrap() > 0);
    }
    assert!(server.requests.lock().unwrap().is_empty());
}
