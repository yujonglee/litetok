mod common;

use std::sync::Arc;

use axum::{
    body::{to_bytes, Body},
    http::{Request, StatusCode},
    Router,
};
use common::{request, server, state};
use rstest::rstest;
use serde_json::{json, Value};
use stopdividingbyfour_server::{router, App};
use tower::ServiceExt;

#[rstest]
#[tokio::test]
async fn healthz_returns_ok(server: Router) {
    let app = server;
    let response = app
        .oneshot(Request::get("/healthz").body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    let bytes = to_bytes(response.into_body(), 1024).await.unwrap();
    let body: Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(body, json!({"status": "ok"}));
}

#[rstest]
#[tokio::test]
async fn busy_server_rejects_before_parsing_the_request(state: Arc<App>) {
    let _permits = state
        .requests
        .acquire_many(state.requests.available_permits() as u32)
        .await
        .unwrap();
    let (status, body) = request(&router(state.clone()), Value::Null).await;
    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE);
    assert_eq!(body["error"], "server busy");
}

#[rstest]
#[case("gemini-2.5-pro")]
#[case("zai-org/glm-4-9b-chat")]
#[case("moonshotai/Kimi-K2-Instruct")]
#[case("Qwen/Qwen3-8B")]
#[case("embed-v4.0")]
#[case("command-a-03-2025")]
#[case("command-r-plus-08-2024")]
#[case("gemini-3.8-flash")]
#[case("qwen3.7-plus")]
#[case("gpt-6-astra")]
#[case("gpt-4o")]
#[case("org/unknown-model")]
#[tokio::test]
async fn text_matches_sdk_and_preserves_shape(server: Router, #[case] model: &str) {
    let app = server;
    let text = "Hello, world!";
    let expected = stopdividingbyfour::estimate_text(model, text).unwrap();
    for (input, output) in [
        (json!(text), json!(expected.count)),
        (json!([]), json!([])),
        (json!([text]), json!([expected.count])),
        (
            json!([text, "", text]),
            json!([expected.count, 0, expected.count]),
        ),
    ] {
        let (status, headers, body) =
            common::post_json(&app, "/count", json!({"model":model,"text":input}), &[]).await;
        assert_eq!(status, StatusCode::OK, "{body}");
        assert_eq!(body, json!({"text":output}));
        assert_eq!(headers["x-token-count-engine"], "estimate");
        assert_eq!(headers["x-tokenizer"], expected.estimator);
        assert_eq!(
            headers
                .get("x-token-count-fallback")
                .map(|h| h.to_str().unwrap()),
            expected.fallback.map(|r| r.as_str())
        );
        assert!(!headers.contains_key("x-token-count-mode"));
    }
}

#[rstest]
#[tokio::test]
async fn mixed_modalities_keep_independent_lengths_and_order(server: Router) {
    let app = server;
    let model = "gemini-2.5-flash";
    let (status, reply) = request(
        &app,
        json!({
            "model":model, "text":["Hello","","Hello, world!"],
            "image":{"width":100,"height":100},
            "audio":[{"duration_ms":2000},{"duration_ms":1000}],
            "video":[{"duration_ms":1000}]
        }),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{reply}");
    assert_eq!(
        reply,
        json!({"text":[1,0,5],"image":258,"audio":[64,32],"video":[295]})
    );
    let (_, reply) = request(
        &app,
        json!({
            "model":model,"image":[{"width":100,"height":100}],
            "audio":{"duration_ms":1000},"video":{"duration_ms":1000,"include_audio":false}
        }),
    )
    .await;
    assert_eq!(reply, json!({"image":[258],"audio":32,"video":263}));
}

#[rstest]
#[case(json!({"model":"gpt-4o"}))]
#[case(json!({"text":"hello"}))]
#[case(json!({"model":"invalid id","text":"hello"}))]
#[case(json!({"tokenizer":"o200k_base","text":"hi"}))]
#[case(json!({"model":"gpt-4o","texts":["a"]}))]
#[case(json!({"model":"gpt-4o","messages":[]}))]
#[case(json!({"model":"gpt-4o","mode":"estimate","text":"hi"}))]
#[case(json!({"model":"gpt-4o","text":"hi","image":null}))]
#[case(json!({"model":"gpt-4o","text":["hi", 3]}))]
#[case(json!({"model":"gpt-4o","text":"hi","image":[{"width":3,"height":3},{"width":0,"height":1}]}))]
#[case(json!({"model":"gpt-4o","audio":{"duration_ms":100}}))]
#[case(json!({"model":"gemini-2.5-flash","video":{"duration_ms":10,"width":300}}))]
#[case(json!({"model":"gemini-2.5-flash","audio":{"duration_ms":-1}}))]
#[case(json!({"model":"gpt-4o","image":[10,10]}))]
#[tokio::test]
async fn rejects_invalid_requests(server: Router, #[case] body: Value) {
    let app = server;
    let (status, reply) = request(&app, body).await;
    assert!(status.is_client_error(), "{reply}");
    assert!(reply["error"].is_string());
}
