mod common;

use std::{sync::Arc, time::Duration};

use axum::{
    body::{to_bytes, Body, Bytes},
    http::{Request, StatusCode},
    routing::post,
    Router,
};
use common::{serve, state, upstream};
use rstest::rstest;
use stopdividingbyfour_server::{router, App};
use tempfile::TempDir;
use tokio::{sync::Semaphore, time::timeout};
use tower::ServiceExt;

async fn grok(mut app: Arc<App>, status: StatusCode, reply: Bytes) -> (Router, Arc<Semaphore>) {
    let mock = Router::new().route(
        "/v1/tokenize-text",
        post(move |_: Bytes| async move {
            (
                status,
                [("content-type", "application/json; charset=utf-8")],
                reply,
            )
        }),
    );
    let permits = Arc::new(Semaphore::new(1));
    let state = Arc::get_mut(&mut app).unwrap();
    state.requests = permits.clone();
    state.upstreams.grok = Some(upstream(&serve(mock).await, "test-key"));
    (router(app), permits)
}

fn request() -> Request<Body> {
    Request::post("/v1/passthrough/tokenize-text")
        .header("content-type", "application/json")
        .body(Body::from(r#"{"model":"grok-4.7","text":"hello"}"#))
        .unwrap()
}

#[rstest]
#[case(16 * 1024 * 1024 + 1)]
#[case(32 * 1024 * 1024)]
#[tokio::test]
async fn large_success_preserves_status_content_type_and_bytes(
    state: (Arc<App>, TempDir),
    #[case] size: usize,
) {
    let (app, _dir) = state;
    let mut payload = br#"{"token_ids":["#.to_vec();
    payload.resize(size - 2, b' ');
    payload.extend_from_slice(b"]}");
    let expected = Bytes::from(payload);
    let (server, permits) = grok(app, StatusCode::CREATED, expected.clone()).await;
    let response = server.oneshot(request()).await.unwrap();
    assert_eq!(response.status(), StatusCode::CREATED);
    assert_eq!(response.headers()["x-token-count-engine"], "passthrough");
    assert_eq!(
        response.headers()["content-type"],
        "application/json; charset=utf-8"
    );
    assert_eq!(permits.available_permits(), 0);
    let body = to_bytes(response.into_body(), size).await.unwrap();
    assert_eq!(body.len(), size);
    assert!(body == expected);
    assert_eq!(permits.available_permits(), 1);
}

#[rstest]
#[tokio::test]
async fn dropping_a_backpressured_body_releases_the_slot(state: (Arc<App>, TempDir)) {
    let (app, _dir) = state;
    let (server, permits) = grok(app, StatusCode::OK, Bytes::from(vec![0; 1024 * 1024])).await;
    let response = server.clone().oneshot(request()).await.unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    let busy = server.oneshot(request()).await.unwrap();
    assert_eq!(busy.status(), StatusCode::SERVICE_UNAVAILABLE);
    drop(response);
    let _permit = timeout(Duration::from_secs(2), permits.acquire())
        .await
        .unwrap()
        .unwrap();
}

#[rstest]
#[tokio::test]
async fn provider_errors_are_still_bounded(state: (Arc<App>, TempDir)) {
    let (app, _dir) = state;
    let oversized = Bytes::from(vec![0; (16 << 20) + 1]);
    let (server, _) = grok(app, StatusCode::UNPROCESSABLE_ENTITY, oversized).await;
    let response = server.oneshot(request()).await.unwrap();
    assert_eq!(response.status(), StatusCode::SERVICE_UNAVAILABLE);
    assert!(!response.headers().contains_key("x-token-count-engine"));
    let body = to_bytes(response.into_body(), 1024).await.unwrap();
    assert_eq!(
        body,
        r#"{"error":"the provider could not count the request"}"#
    );
}
