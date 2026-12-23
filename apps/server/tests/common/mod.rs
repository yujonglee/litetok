#![allow(dead_code)]

use std::{
    fs,
    sync::{Arc, Mutex},
    time::Duration,
};

use axum::{
    body::{to_bytes, Body},
    http::{HeaderMap, Request, StatusCode},
    routing::MethodRouter,
    Json, Router,
};
use rstest::fixture;
use serde_json::Value;
use sha2::{Digest, Sha256};
use stopdividingbyfour_registry::ModelCatalog;
use stopdividingbyfour_server::{router, App, HfCache, UpstreamConfig, Upstreams};
use tempfile::TempDir;
use tokio::net::TcpListener;
use tower::ServiceExt;

pub const WORDS: &[u8] = br#"{
    "version":"1.0",
    "pre_tokenizer":{"type":"WhitespaceSplit"},
    "model":{"type":"WordLevel","vocab":{"[UNK]":0,"hello":1},"unk_token":"[UNK]"}
}"#;

pub async fn post_json(
    app: &Router,
    uri: &str,
    body: Value,
    extra_headers: &[(&str, &str)],
) -> (StatusCode, HeaderMap, Value) {
    let mut builder = Request::post(uri).header("content-type", "application/json");
    for &(name, value) in extra_headers {
        builder = builder.header(name, value);
    }
    post(app, builder.body(Body::from(body.to_string())).unwrap()).await
}

pub async fn post(app: &Router, request: Request<Body>) -> (StatusCode, HeaderMap, Value) {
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

pub async fn request(app: &Router, body: Value) -> (StatusCode, Value) {
    let (status, _, json) = post_json(app, "/count", body, &[]).await;
    (status, json)
}

pub async fn serve(mock: Router) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base_url = format!("http://{}", listener.local_addr().unwrap());
    tokio::spawn(async move { axum::serve(listener, mock).await.unwrap() });
    base_url
}

pub fn upstream(base_url: &str, key: &str) -> UpstreamConfig {
    UpstreamConfig {
        base_url: base_url.into(),
        api_key: key.into(),
        anthropic_version: None,
    }
}

pub type Requests = Arc<Mutex<Vec<(HeaderMap, Value)>>>;

pub fn record(
    requests: &Requests,
    reply: impl Fn(&Value) -> (StatusCode, Value) + Clone + Send + Sync + 'static,
) -> MethodRouter {
    let log = requests.clone();
    axum::routing::post(
        move |headers: HeaderMap, Json(body): Json<Value>| async move {
            let (status, response) = reply(&body);
            log.lock().unwrap().push((headers, body));
            (status, Json(response))
        },
    )
}

pub fn app(catalog: ModelCatalog, dir: &TempDir) -> App {
    let cache = HfCache::new(dir.path().into(), 1024, Duration::from_secs(60), 2);
    App::new(
        catalog,
        cache,
        32,
        2 * 1024 * 1024,
        Duration::from_secs(30),
        Upstreams::default(),
    )
    .unwrap()
}

#[fixture]
pub fn state() -> (Arc<App>, TempDir) {
    let dir = tempfile::tempdir().unwrap();
    let catalog = ModelCatalog::read(ModelCatalog::bundled_dir()).unwrap();
    (Arc::new(app(catalog, &dir)), dir)
}

#[fixture]
pub fn server(state: (Arc<App>, TempDir)) -> (Router, TempDir) {
    (router(state.0), state.1)
}

#[fixture]
pub fn vocabulary() -> (TempDir, String) {
    let dir = tempfile::tempdir().unwrap();
    let digest = format!("{:x}", Sha256::digest(WORDS));
    fs::write(dir.path().join(&digest), WORDS).unwrap();
    (dir, digest)
}
