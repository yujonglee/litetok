use std::{fs, ptr, sync::Arc, time::Duration};

use axum::{
    body::{to_bytes, Body},
    http::{HeaderMap, Request, StatusCode},
    routing::post,
    Json, Router,
};
use rstest::{fixture, rstest};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use stopdividingbyfour::Tokenizer;
use stopdividingbyfour_registry::{LabelSource, ModelCatalog};
use stopdividingbyfour_tokenizers::{count_raw, tiktoken};
use tempfile::TempDir;
use tokio::net::TcpListener;
use tower::ServiceExt;

use crate::{cache::TokenizerCache, config::UpstreamConfig, router, App};

const WORDS: &[u8] = br#"{
    "version":"1.0",
    "pre_tokenizer":{"type":"WhitespaceSplit"},
    "model":{"type":"WordLevel","vocab":{"[UNK]":0,"hello":1},"unk_token":"[UNK]"}
}"#;

async fn post_json(
    app: &Router,
    uri: &str,
    body: Value,
    extra_headers: &[(&str, &str)],
) -> (StatusCode, HeaderMap, Value) {
    let mut builder = Request::post(uri).header("content-type", "application/json");
    for &(name, value) in extra_headers {
        builder = builder.header(name, value);
    }
    let request = builder.body(Body::from(body.to_string())).unwrap();
    let response = app.clone().oneshot(request).await.unwrap();
    let status = response.status();
    let headers = response.headers().clone();
    let bytes = to_bytes(response.into_body(), 64 * 1024).await.unwrap();
    let json = if bytes.is_empty() {
        Value::Null
    } else {
        serde_json::from_slice(&bytes).unwrap_or(Value::Null)
    };
    (status, headers, json)
}

async fn request(app: &Router, body: Value) -> (StatusCode, Value) {
    let (status, _, json) = post_json(app, "/count", body, &[]).await;
    (status, json)
}

#[fixture]
fn state() -> (Arc<App>, TempDir) {
    let dir = tempfile::tempdir().unwrap();
    let catalog = ModelCatalog::read(ModelCatalog::bundled_dir()).unwrap();
    let cache = TokenizerCache::new(dir.path().into(), 1024, Duration::from_secs(60), 2);
    (
        Arc::new(App::new(
            catalog,
            cache,
            32,
            2 * 1024 * 1024,
            Duration::from_secs(30),
            None,
            None,
        )),
        dir,
    )
}

#[fixture]
fn server(state: (Arc<App>, TempDir)) -> (Router, TempDir) {
    (router(state.0), state.1)
}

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
            "count": Tokenizer::from_name("llama3").unwrap().count_estimate(text),
        })
    );

    for (model, expected_tokenizer, encoding) in [
        ("gpt-4o", "o200k_base", "o200k_base"),
        ("gpt-4o-2024-08-06", "o200k_base", "o200k_base"),
        ("gpt-oss-custom", "o200k_base", "o200k_harmony"),
        ("text-davinci-003", "p50k_base", "p50k_base"),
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
#[case::missing_selector(json!({"mode":"estimate","text":""}), StatusCode::BAD_REQUEST)]
#[case::ambiguous_selector(json!({"tokenizer":"llama3","model":"gpt-4o","mode":"exact","text":""}), StatusCode::BAD_REQUEST)]
#[case::missing_input(json!({"tokenizer":"llama3","mode":"estimate"}), StatusCode::BAD_REQUEST)]
#[case::ambiguous_input(json!({"tokenizer":"llama3","mode":"estimate","text":"a","texts":["b"]}), StatusCode::BAD_REQUEST)]
#[case::unknown(json!({"tokenizer":"../invalid","mode":"exact","text":""}), StatusCode::NOT_FOUND)]
#[case::unsupported(json!({"tokenizer":"claude-4.7-5.x","mode":"exact","text":""}), StatusCode::UNPROCESSABLE_ENTITY)]
#[case::tekken(json!({"model":"mistralai/Devstral-Small-2505","mode":"exact","text":"hello"}), StatusCode::UNPROCESSABLE_ENTITY)]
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

#[rstest]
#[tokio::test]
async fn openai_responses_shape_counts_text_conversations_instructions_and_tools(
    server: (Router, TempDir),
) {
    let (app, _dir) = server;

    let (status, headers, body) = post_json(
        &app,
        "/v1/responses/input_tokens",
        json!({
            "model": "gpt-4o",
            "input": "Tell me a joke."
        }),
        &[],
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(headers["x-tokenizer"], "o200k_base");
    assert_eq!(headers["x-token-count-mode"], "exact");
    assert_eq!(headers["x-token-count-engine"], "tiktoken");
    assert_eq!(
        body,
        json!({
            "object": "response.input_tokens",
            "input_tokens": tiktoken("o200k_base").unwrap().encode_ordinary("Tell me a joke.").len()
        })
    );

    let (status, headers, body) = post_json(
        &app,
        "/v1/responses/input_tokens?mode=estimate",
        json!({
            "model": "gpt-4o",
            "instructions": "You are a helpful assistant.",
            "tools": [{
                "type": "function",
                "name": "get_weather",
                "description": "Get weather",
                "parameters": {"type": "object", "properties": {"location": {"type": "string"}}}
            }],
            "input": [
                {"role": "user", "content": [{"type": "input_text", "text": "Weather in SF?"}]},
                {"type": "function_call", "name": "get_weather", "arguments": "{\"location\":\"SF\"}"},
                {"type": "function_call_output", "output": "Sunny, 68F"}
            ]
        }),
        &[],
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(headers["x-token-count-mode"], "estimate");
    assert_eq!(headers["x-token-count-engine"], "estimate");
    assert_eq!(body["object"], "response.input_tokens");
    assert!(body["input_tokens"].as_u64().unwrap() > 10);

    let (status, _, body) = post_json(
        &app,
        "/v1/responses/input_tokens",
        json!({
            "model": "gpt-4o",
            "input": [{
                "role": "user",
                "content": [
                    {"type": "input_image", "image_url": "https://example.com/chart.png"},
                    {"type": "input_text", "text": "Summarize this chart."}
                ]
            }]
        }),
        &[],
    )
    .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(body["error"]["code"], "unsupported_content");
}

#[rstest]
#[tokio::test]
async fn anthropic_messages_shape_counts_blocks_and_returns_anthropic_errors(
    server: (Router, TempDir),
) {
    let (app, _dir) = server;

    let (status, headers, body) = post_json(
        &app,
        "/v1/messages/count_tokens",
        json!({
            "model": "claude-sonnet-5-5",
            "system": [{"type": "text", "text": "You are a scientist"}],
            "tools": [{
                "name": "get_weather",
                "description": "Get weather",
                "input_schema": {"type": "object", "properties": {"location": {"type": "string"}}}
            }],
            "messages": [
                {"role": "user", "content": "Hello, Claude"},
                {"role": "assistant", "content": [
                    {"type": "thinking", "thinking": "Let me think.", "signature": "sig"},
                    {"type": "tool_use", "id": "toolu_1", "name": "get_weather", "input": {"location": "SF"}}
                ]},
                {"role": "user", "content": [
                    {"type": "tool_result", "tool_use_id": "toolu_1", "content": "Sunny"}
                ]}
            ]
        }),
        &[],
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(headers["x-token-count-mode"], "estimate");
    assert_eq!(headers["x-token-count-engine"], "estimate");
    assert!(body["input_tokens"].as_u64().unwrap() > 10);

    let (status, _, body) = post_json(
        &app,
        "/v1/messages/count_tokens",
        json!({
            "model": "claude-sonnet-5-5",
            "messages": [{"role": "user", "content": "Hello"}]
        }),
        &[("x-token-count-mode", "exact")],
    )
    .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(body["type"], "error");
    assert_eq!(body["error"]["type"], "invalid_request_error");

    let (status, _, body) = post_json(
        &app,
        "/v1/messages/count_tokens",
        json!({
            "model": "claude-sonnet-5-5",
            "messages": [{
                "role": "user",
                "content": [
                    {"type": "document", "source": {"type": "base64", "media_type": "application/pdf", "data": "AAAA"}},
                    {"type": "text", "text": "Summarize"}
                ]
            }]
        }),
        &[],
    )
    .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(body["type"], "error");
    assert_eq!(body["error"]["type"], "invalid_request_error");
}

#[rstest]
#[tokio::test]
async fn passthrough_routes_are_omitted_without_keys_and_forward_when_configured(
    server: (Router, TempDir),
) {
    let (app, _dir) = server;
    let (status, _, _) = post_json(
        &app,
        "/v1/passthrough/responses/input_tokens",
        json!({"model": "gpt-4o", "input": "hi"}),
        &[],
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);

    let (status, _, _) = post_json(
        &app,
        "/v1/passthrough/messages/count_tokens",
        json!({"model": "claude-sonnet-4-6", "messages": []}),
        &[],
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);

    let mock_upstream = Router::new()
        .route(
            "/v1/responses/input_tokens",
            post(|headers: HeaderMap, Json(body): Json<Value>| async move {
                assert_eq!(headers["authorization"], "Bearer test-openai-key");
                assert_eq!(body["model"], "gpt-4o");
                Json(json!({"object": "response.input_tokens", "input_tokens": 77}))
            }),
        )
        .route(
            "/v1/messages/count_tokens",
            post(|headers: HeaderMap, Json(body): Json<Value>| async move {
                assert_eq!(headers["x-api-key"], "test-anthropic-key");
                assert_eq!(headers["anthropic-version"], "2023-06-01");
                assert_eq!(body["model"], "claude-sonnet-4-6");
                Json(json!({"input_tokens": 88}))
            }),
        );

    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let task = tokio::spawn(async move {
        let _ = axum::serve(listener, mock_upstream).await;
    });

    let dir = tempfile::tempdir().unwrap();
    let catalog = ModelCatalog::read(ModelCatalog::bundled_dir()).unwrap();
    let cache = TokenizerCache::new(dir.path().into(), 1024, Duration::from_secs(60), 2);
    let base_url = format!("http://{addr}");
    let configured = router(Arc::new(App::new(
        catalog,
        cache,
        32,
        2 * 1024 * 1024,
        Duration::from_secs(30),
        Some(UpstreamConfig {
            base_url: base_url.clone(),
            api_key: "test-openai-key".into(),
            anthropic_version: None,
        }),
        Some(UpstreamConfig {
            base_url,
            api_key: "test-anthropic-key".into(),
            anthropic_version: Some("2023-06-01".into()),
        }),
    )));

    let (status, headers, body) = post_json(
        &configured,
        "/v1/passthrough/responses/input_tokens",
        json!({"model": "gpt-4o", "input": "hi"}),
        &[],
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(headers["x-token-count-engine"], "passthrough");
    assert_eq!(
        body,
        json!({"object": "response.input_tokens", "input_tokens": 77})
    );

    let (status, headers, body) = post_json(
        &configured,
        "/v1/passthrough/messages/count_tokens",
        json!({"model": "claude-sonnet-4-6", "messages": []}),
        &[],
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(headers["x-token-count-engine"], "passthrough");
    assert_eq!(body, json!({"input_tokens": 88}));

    task.abort();
}

#[fixture]
fn vocabulary() -> (TempDir, String) {
    let dir = tempfile::tempdir().unwrap();
    let digest = format!("{:x}", Sha256::digest(WORDS));
    fs::write(dir.path().join(&digest), WORDS).unwrap();
    (dir, digest)
}

#[rstest]
#[tokio::test]
async fn model_and_tokenizer_share_the_same_pinned_vocabulary(vocabulary: (TempDir, String)) {
    let (dir, digest) = vocabulary;
    let variant = std::str::from_utf8(WORDS)
        .unwrap()
        .replace("WhitespaceSplit", "Whitespace");
    let variant_digest = format!("{:x}", Sha256::digest(variant.as_bytes()));
    fs::write(dir.path().join(&variant_digest), variant).unwrap();
    let family = dir.path().join("wordlevel");
    fs::create_dir(&family).unwrap();
    fs::write(
        family.join("words.toml"),
        format!(
            r#"
        evidence = "measured"
        label_source = "org/example"
        text_counts_sha256 = "{digest}"
        [[variant]]
        file = "tokenizer.json"
        sha256 = "{digest}"
        [variant.checkpoints]
        "org/example" = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"
        [[variant]]
        file = "tokenizer.json"
        sha256 = "{variant_digest}"
        [variant.checkpoints]
        "org/variant" = "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb"
        "org/mirror" = "cccccccccccccccccccccccccccccccccccccccc"
    "#
        ),
    )
    .unwrap();
    let catalog = ModelCatalog::read(dir.path()).unwrap();
    let mirrors = catalog.checkpoints("org/variant");
    assert_eq!(mirrors.len(), 2);
    assert_eq!(mirrors, catalog.checkpoints("org/mirror"));
    assert!(mirrors.iter().all(
        |pin| matches!(pin, LabelSource::HuggingFace { sha256, .. } if *sha256 == variant_digest)
    ));
    let cache = TokenizerCache::new(dir.path().into(), 1024, Duration::from_secs(60), 2);
    let app = router(Arc::new(App::new(
        catalog,
        cache,
        32,
        2 * 1024 * 1024,
        Duration::from_secs(30),
        None,
        None,
    )));
    let (status, body) = request(
        &app,
        json!({"model": "org/example", "mode": "exact", "text": "hello there"}),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        body,
        json!({"tokenizer": "words", "mode": "exact", "engine": "huggingface", "count": 2})
    );
    fs::remove_file(dir.path().join(digest)).unwrap();
    let (status, body) = request(
        &app,
        json!({"tokenizer": "words", "mode": "exact", "text": "hello!"}),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["count"], 1);
    let (status, body) = request(
        &app,
        json!({"model": "org/variant", "mode": "exact", "text": "hello!"}),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        body,
        json!({"tokenizer": "words", "mode": "exact", "engine": "huggingface", "count": 2})
    );
}

#[rstest]
#[tokio::test]
async fn concurrent_misses_share_one_load_and_failed_loads_can_retry(
    vocabulary: (TempDir, String),
) {
    let (dir, digest) = vocabulary;
    let cache = TokenizerCache::new(dir.path().into(), 1024, Duration::from_secs(60), 2);
    let load = || cache.get(&digest, ["invalid-url".into()]);
    fs::write(dir.path().join(&digest), b"corrupt").unwrap();
    assert!(load().await.is_err());
    fs::write(dir.path().join(&digest), WORDS).unwrap();
    let (first, second) = tokio::try_join!(load(), load()).unwrap();
    assert!(ptr::eq(first.get_model(), second.get_model()));
}

#[rstest]
#[tokio::test]
async fn idle_eviction_keeps_in_flight_handles_alive(vocabulary: (TempDir, String)) {
    let (dir, digest) = vocabulary;
    let cache = TokenizerCache::new(dir.path().into(), 1024, Duration::from_millis(5), 2);
    let first = cache.get(&digest, ["invalid-url".into()]).await.unwrap();
    tokio::time::sleep(Duration::from_millis(20)).await;
    let second = cache.get(&digest, ["invalid-url".into()]).await.unwrap();
    assert!(!ptr::eq(first.get_model(), second.get_model()));
    assert_eq!(count_raw(&first, "hello").unwrap(), 1);
}
