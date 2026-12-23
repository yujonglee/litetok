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
use stopdividingbyfour::TextTokenizer;
use stopdividingbyfour_server::{router, App};
use stopdividingbyfour_tokenizers::tiktoken;
use tempfile::TempDir;
use tower::ServiceExt;

#[rstest]
#[tokio::test]
async fn healthz_returns_ok(server: (Router, TempDir)) {
    let (app, _dir) = server;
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
async fn busy_server_rejects_before_parsing_the_request(state: (Arc<App>, TempDir)) {
    let (state, _dir) = state;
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
#[tokio::test]
async fn estimates_and_all_tiktoken_encodings_work_without_downloading(server: (Router, TempDir)) {
    let (app, dir) = server;
    let text = "Hello, 세계!";

    let (status, body) = request(
        &app,
        json!({"tokenizer": "llama3", "mode": "estimate", "text": text}),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        body,
        json!({
            "tokenizer": "llama3",
            "mode": "estimate",
            "engine": "estimate",
            "estimator": "llama3",
            "fallback": null,
            "count": TextTokenizer::from_name("llama3").unwrap().count_estimate(text),
        })
    );

    for (model, expected_tokenizer, encoding) in [
        ("gpt-4o", "o200k_base", "o200k_base"),
        ("gpt-4o-2024-08-06", "o200k_base", "o200k_base"),
        ("gpt-oss-custom", "o200k_base", "o200k_harmony"),
        ("text-davinci-003", "p50k_base", "p50k_base"),
        ("davinci", "r50k_base", "r50k_base"),
        ("gpt-2", "r50k_base", "gpt2"),
    ] {
        let (status, body) =
            request(&app, json!({"model": model, "mode": "exact", "text": text})).await;
        assert_eq!(status, StatusCode::OK, "model {model} failed: {body}");
        let expected = tiktoken(encoding).unwrap().encode_ordinary(text).len();
        assert_eq!(
            body,
            json!({
                "tokenizer": expected_tokenizer,
                "mode": "exact",
                "engine": "tiktoken",
                "fallback": null,
                "count": expected,
            }),
            "mismatch for {model}"
        );
    }

    assert_eq!(dir.path().read_dir().unwrap().count(), 0);
}

#[rstest]
#[tokio::test]
async fn native_count_supports_texts_messages_and_auto_fallback(server: (Router, TempDir)) {
    let (app, _dir) = server;

    let (status, body) = request(
        &app,
        json!({
            "model": "gpt-4o",
            "texts": ["Hello", "world"],
        }),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["mode"], "exact");
    assert_eq!(body["engine"], "tiktoken");
    assert_eq!(body["count"], 2);

    let (status, body) = request(
        &app,
        json!({
            "model": "claude-sonnet-5-5",
            "messages": [
                {"role": "user", "content": "Hello, Claude!"}
            ],
        }),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["mode"], "estimate");
    assert_eq!(body["engine"], "estimate");
    assert!(body["count"].as_u64().unwrap() > 0);
}

#[rstest]
#[case("gemini-2.5-pro", "auto", "o200k_base", json!("no_estimator"))]
#[case("zai-org/glm-4-9b-chat", "auto", "o200k_base", json!("no_estimator"))]
#[case("moonshotai/Kimi-K2-Instruct", "auto", "o200k_base", json!("no_estimator"))]
#[case("Qwen/Qwen3-8B", "estimate", "qwen3", Value::Null)]
#[case("gemini-3.5-flash", "estimate", "gemma4-json", Value::Null)]
#[case(
    "meta-models/Muse-Spark-Open-816B-A42B",
    "estimate",
    "muse-spark",
    Value::Null
)]
#[case("gemini-3.8-flash", "auto", "o200k_base", json!("unknown_model"))]
#[case("qwen3.7-plus", "estimate", "o200k_base", json!("unknown_model"))]
#[case("gpt-6-astra", "auto", "o200k_base", Value::Null)]
#[case("mistral-medium-2312", "estimate", "mistral-sp-v1", Value::Null)]
#[case("mistral-medium-3-5", "estimate", "mistral-nemo", Value::Null)]
#[case("mistral-5-flash", "estimate", "nemochonk", Value::Null)]
#[tokio::test]
async fn best_effort_matches_sdk(
    server: (Router, TempDir),
    #[case] model: &str,
    #[case] mode: &str,
    #[case] estimator: &str,
    #[case] reason: Value,
) {
    let (app, _dir) = server;
    let texts = ["Hello, 세계!", "Another text"];
    let (status, body) = request(&app, json!({"model": model, "mode": mode, "texts": texts})).await;
    assert_eq!(status, StatusCode::OK);
    let count: usize = texts
        .iter()
        .map(|text| {
            stopdividingbyfour::estimate_text(model, text)
                .unwrap()
                .count
        })
        .sum();
    assert_eq!(
        body,
        json!({
            "tokenizer": estimator, "mode": "estimate", "engine": "estimate",
            "estimator": estimator, "count": count, "fallback": reason
        })
    );
}

#[rstest]
#[case::unknown_exact(json!({"model":"no-such-model","mode":"exact","text":""}), StatusCode::NOT_FOUND)]
#[case::unknown_tokenizer(json!({"tokenizer":"no-such-tokenizer","text":""}), StatusCode::NOT_FOUND)]
#[case::invalid_model(json!({"model":"invalid id","text":""}), StatusCode::NOT_FOUND)]
#[case::strict_tokenizer(json!({"tokenizer":"gemma3-sp","mode":"estimate","text":""}), StatusCode::UNPROCESSABLE_ENTITY)]
#[case::missing_selector(json!({"mode":"estimate","text":""}), StatusCode::BAD_REQUEST)]
#[case::ambiguous_selector(json!({"tokenizer":"llama3","model":"gpt-4o","mode":"exact","text":""}), StatusCode::BAD_REQUEST)]
#[case::missing_input(json!({"tokenizer":"llama3","mode":"estimate"}), StatusCode::BAD_REQUEST)]
#[case::ambiguous_input(json!({"tokenizer":"llama3","mode":"estimate","text":"a","texts":["b"]}), StatusCode::BAD_REQUEST)]
#[case::unknown(json!({"tokenizer":"../invalid","mode":"exact","text":""}), StatusCode::NOT_FOUND)]
#[case::unsupported(json!({"tokenizer":"claude-4.7-5.x","mode":"exact","text":""}), StatusCode::UNPROCESSABLE_ENTITY)]
#[case::invalid_mode(json!({"tokenizer":"llama3","mode":"invalid","text":""}), StatusCode::UNPROCESSABLE_ENTITY)]
#[tokio::test]
async fn rejects_invalid_requests(
    server: (Router, TempDir),
    #[case] body: Value,
    #[case] status: StatusCode,
) {
    let (app, dir) = server;
    assert_eq!(request(&app, body).await.0, status);
    assert_eq!(dir.path().read_dir().unwrap().count(), 0);
}
