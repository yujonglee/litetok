use std::{fs, ptr};

use axum::{
    body::{to_bytes, Body},
    http::Request,
};
use rstest::{fixture, rstest};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use tempfile::TempDir;
use tower::ServiceExt;

use super::*;

const WORDS: &[u8] = br#"{
    "version":"1.0",
    "pre_tokenizer":{"type":"WhitespaceSplit"},
    "model":{"type":"WordLevel","vocab":{"[UNK]":0,"hello":1},"unk_token":"[UNK]"}
}"#;

async fn request(app: &Router, body: Value) -> (StatusCode, Value) {
    let request = Request::post("/count")
        .header("content-type", "application/json")
        .body(Body::from(body.to_string()))
        .unwrap();
    let response = app.clone().oneshot(request).await.unwrap();
    let status = response.status();
    let bytes = to_bytes(response.into_body(), 1024).await.unwrap();
    (status, serde_json::from_slice(&bytes).unwrap())
}

#[fixture]
fn state() -> (Arc<App>, TempDir) {
    let dir = tempfile::tempdir().unwrap();
    let catalog = ModelCatalog::read(ModelCatalog::bundled_dir()).unwrap();
    let cache = TokenizerCache::new(dir.path().into(), 1024, Duration::from_secs(60));
    (Arc::new(App::new(catalog, cache)), dir)
}

#[fixture]
fn server(state: (Arc<App>, TempDir)) -> (Router, TempDir) {
    (router(state.0), state.1)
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
async fn estimates_and_bundled_counts_use_the_runtime_without_downloading(
    server: (Router, TempDir),
) {
    let (app, dir) = server;
    let text = "Hello, 세계!";
    let (status, body) = request(
        &app,
        json!({"tokenizer":"llama3","mode":"estimate","text":text}),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        body["count"],
        Tokenizer::from_name("llama3").unwrap().count_estimate(text)
    );

    let (status, body) = request(&app, json!({"model":"gpt-4o","mode":"exact","text":text})).await;
    assert_eq!(status, StatusCode::OK);
    let expected = Tokenizer::from_model("gpt-4o")
        .unwrap()
        .count_exact(text)
        .unwrap();
    assert_eq!(
        body,
        json!({"tokenizer":"o200k_base","mode":"exact","count":expected})
    );
    assert_eq!(dir.path().read_dir().unwrap().count(), 0);
}

#[rstest]
#[case::missing(json!({"mode":"estimate","text":""}), StatusCode::BAD_REQUEST)]
#[case::ambiguous(json!({"tokenizer":"llama3","model":"gpt-4o","mode":"exact","text":""}), StatusCode::BAD_REQUEST)]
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
    let cache = TokenizerCache::new(dir.path().into(), 1024, Duration::from_secs(60));
    let app = router(Arc::new(App::new(catalog, cache)));
    let (status, body) = request(
        &app,
        json!({"model":"org/example","mode":"exact","text":"hello there"}),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body, json!({"tokenizer":"words","mode":"exact","count":2}));
    fs::remove_file(dir.path().join(digest)).unwrap();
    let (status, body) = request(
        &app,
        json!({"tokenizer":"words","mode":"exact","text":"hello!"}),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["count"], 1);
    let (status, body) = request(
        &app,
        json!({"model":"org/variant","mode":"exact","text":"hello!"}),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body, json!({"tokenizer":"words","mode":"exact","count":2}));
}

#[rstest]
#[tokio::test]
async fn concurrent_misses_share_one_load_and_failed_loads_can_retry(
    vocabulary: (TempDir, String),
) {
    let (dir, digest) = vocabulary;
    let cache = TokenizerCache::new(dir.path().into(), 1024, Duration::from_secs(60));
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
    let cache = TokenizerCache::new(dir.path().into(), 1024, Duration::from_millis(5));
    let first = cache.get(&digest, ["invalid-url".into()]).await.unwrap();
    tokio::time::sleep(Duration::from_millis(20)).await;
    let second = cache.get(&digest, ["invalid-url".into()]).await.unwrap();
    assert!(!ptr::eq(first.get_model(), second.get_model()));
    assert_eq!(count_raw(&first, "hello").unwrap(), 1);
}
