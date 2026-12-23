mod common;

use std::sync::Arc;

use axum::{
    body::{to_bytes, Body},
    http::{Request, StatusCode},
    routing::post,
    Json, Router,
};
use common::{serve, state, upstream};
use rstest::rstest;
use serde_json::{json, Value};
use stopdividingbyfour_server::{router, App};
use tempfile::TempDir;
use tower::ServiceExt;

#[rstest]
#[tokio::test]
async fn grok_response_limit_is_distinct_from_an_outage(state: (Arc<App>, TempDir)) {
    const LIMIT: usize = 16 << 20;
    let (mut app, _dir) = state;
    let mock = Router::new().route(
        "/v1/tokenize-text",
        post(|Json(input): Json<Value>| async move {
            let mut body = br#"{"token_ids":[]}"#.to_vec();
            body.resize(LIMIT + input["text"].as_str().unwrap().len(), b' ');
            ([("content-type", "application/json")], body)
        }),
    );
    Arc::get_mut(&mut app).unwrap().upstreams.grok = Some(upstream(&serve(mock).await, "test-key"));
    let server = router(app);
    let count = |text: &str| {
        let request = Request::post("/v1/passthrough/tokenize-text")
            .header("content-type", "application/json")
            .body(Body::from(
                json!({"model":"grok-4.7","text":text}).to_string(),
            ))
            .unwrap();
        server.clone().oneshot(request)
    };

    let response = count("").await.unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(response.headers()["x-token-count-engine"], "passthrough");
    assert_eq!(
        to_bytes(response.into_body(), LIMIT).await.unwrap().len(),
        LIMIT
    );

    let response = count("x").await.unwrap();
    assert_eq!(response.status(), StatusCode::BAD_GATEWAY);
    assert!(!response.headers().contains_key("x-token-count-engine"));
    let body = to_bytes(response.into_body(), 1024).await.unwrap();
    assert_eq!(
        serde_json::from_slice::<Value>(&body).unwrap(),
        json!({"error": "provider response exceeds 16777216 bytes"})
    );
}
