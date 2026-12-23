mod common;

use std::{fs, sync::Arc, time::Duration};

use axum::{
    body::Body,
    http::{Request, StatusCode},
    Router,
};
use common::{post_json, record, request, serve, upstream, vocabulary, Requests};
use rstest::{fixture, rstest};
use serde_json::{json, Value};
use stopdividingbyfour_registry::ModelCatalog;
use stopdividingbyfour_server::{router, App, HfCache, Upstreams};
use tempfile::TempDir;

const BODY_LIMIT: usize = 2 * 1024 * 1024;

const FAMILY: &str = r#"
evidence = "documented"

[[source]]
kind = 'provider'
reference = "https://example.com"
models = ["gpt-api", "claude-api", "uncalibrated", "unsupported"]

[[count_api]]
provider = "openai"
reference = "https://example.com"
models = ["gpt-api", "uncalibrated"]

[count_api.single_message_overhead]
gpt-api = 7

[[count_api]]
provider = "anthropic"
reference = "https://example.com"
models = ["claude-api"]

[count_api.single_message_overhead]
claude-api = 8
"#;

struct Server {
    app: Router,
    requests: Requests,
    _dir: TempDir,
}

impl Server {
    fn bodies(&self) -> Vec<Value> {
        let requests = self.requests.lock().unwrap();
        requests.iter().map(|(_, body)| body.clone()).collect()
    }
}

async fn start(fallback: bool, status: StatusCode, reply: Value) -> Server {
    let requests = Requests::default();
    let count = record(&requests, move |_| (status, reply.clone()));
    let mock = Router::new()
        .route("/v1/responses/input_tokens", count.clone())
        .route("/v1beta/models/gemini-4-carbon:countTokens", count.clone())
        .route("/v1/messages/count_tokens", count);
    let base_url = serve(mock).await;

    let (dir, digest) = vocabulary();
    let words = dir.path().join("families/wordlevel");
    fs::create_dir_all(&words).unwrap();
    fs::write(
        words.join("words.toml"),
        format!(
            r#"
        evidence = "measured"
        label_source = "org/pinned"
        text_counts_sha256 = "{digest}"
        [[source]]
        kind = "huggingface"
        file = "tokenizer.json"
        sha256 = "{digest}"
        [source.checkpoints]
        "org/pinned" = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"
        [[count_api]]
        provider = "openai"
        reference = "https://example.com"
        models = ["org/pinned"]
        [count_api.single_message_overhead]
        "org/pinned" = 7
    "#
        ),
    )
    .unwrap();
    let kind = dir.path().join("families/unknown");
    fs::create_dir_all(&kind).unwrap();
    fs::write(kind.join("api-only.toml"), FAMILY).unwrap();
    for name in [
        "bpe/o200k_base.toml",
        "unknown/claude-4.7-5.x.toml",
        "unknown/gemini.toml",
        "unknown/codestral-2508.toml",
    ] {
        let target = dir.path().join("families").join(name);
        fs::create_dir_all(target.parent().unwrap()).unwrap();
        fs::copy(ModelCatalog::bundled_dir().join(name), target).unwrap();
    }
    let app = App::new(
        ModelCatalog::read(&dir.path().join("families")).unwrap(),
        HfCache::new(dir.path().into(), 1024, Duration::from_secs(60), 2),
        1,
        BODY_LIMIT,
        Duration::from_secs(30),
        Upstreams {
            openai: Some(upstream(&base_url, "openai-key")),
            mistral: Some(upstream(&base_url, "mistral-key")),
            anthropic: Some(upstream(&base_url, "anthropic-key")),
            gemini: Some(upstream(&base_url, "gemini-key")),
            ..Default::default()
        },
    )
    .unwrap();
    Server {
        app: router(Arc::new(app.with_count_api_fallback(fallback))),
        requests,
        _dir: dir,
    }
}

#[fixture]
async fn server() -> Server {
    start(true, StatusCode::OK, json!({"input_tokens": 20})).await
}

#[rstest]
#[case::one_text("gpt-api", json!({"text": "hi"}), 13, 1)]
#[case::each_text_is_its_own_request("claude-api", json!({"texts": ["hi", "", "yo"]}), 24, 2)]
#[case::messages_keep_framing("claude-api", json!({"messages": [{"role": "user", "content": "hi"}]}), 20, 1)]
#[case::messages_need_no_framing("uncalibrated", json!({"messages": [{"role": "user", "content": "hi"}]}), 20, 1)]
#[tokio::test]
async fn native_requests_fall_back_to_the_provider(
    #[future(awt)] server: Server,
    #[case] model: &str,
    #[case] mut body: Value,
    #[case] count: usize,
    #[case] requests: usize,
) {
    body["model"] = model.into();
    let (status, body) = request(&server.app, body).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        body,
        json!({"tokenizer": "api-only", "mode": "estimate", "engine": "api", "count": count, "fallback": null})
    );
    assert_eq!(server.bodies().len(), requests);
}

#[rstest]
#[tokio::test]
async fn codestral_uses_mistral_responses_and_only_subtracts_framing_for_text(
    #[future(awt)] server: Server,
) {
    let model = "codestral-latest";
    let messages = json!([{"role": "user", "content": "hi"}]);
    let (status, text) = request(&server.app, json!({"model": model, "text": "hi"})).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(text["count"], 17);
    assert_eq!(text["engine"], "api");
    let (status, chat) = request(&server.app, json!({"model": model, "messages": messages})).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(chat["count"], 20);
    let body = json!({"model": model, "input": "hi", "instructions": "Be brief", "stream": true});
    let (status, headers, reply) =
        post_json(&server.app, "/v1/responses/input_tokens", body, &[]).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(headers["x-token-count-engine"], "api");
    assert_eq!(reply["input_tokens"], 20);
    let input = json!({"model": model, "input": messages});
    assert_eq!(
        server.bodies(),
        [
            input.clone(),
            input,
            json!({"model": model, "input": "hi", "instructions": "Be brief"}),
        ]
    );
    for (headers, _) in server.requests.lock().unwrap().iter() {
        assert_eq!(headers["authorization"], "Bearer mistral-key");
    }
}

#[rstest]
#[case::positional_request(json!(["gemini-4-carbon", null, "auto", "Hello", null, null]), StatusCode::UNPROCESSABLE_ENTITY)]
#[case::positional_message(json!({"model":"gpt-api","messages":[["user","Hello",null]]}), StatusCode::UNPROCESSABLE_ENTITY)]
#[case::object_mode(json!({"model":"gpt-api","mode":{"auto":null},"text":"Hello"}), StatusCode::UNPROCESSABLE_ENTITY)]
#[case::numeric_mode(json!({"model":"gpt-api","mode":0,"text":"Hello"}), StatusCode::UNPROCESSABLE_ENTITY)]
#[case::unknown_message_field(json!({"model":"gpt-api","messages":[{"role":"user","content":"Hello","unknown":null}]}), StatusCode::UNPROCESSABLE_ENTITY)]
#[case::gemini_exact(json!({"model": "gemini-4-carbon", "mode": "exact", "text": "hi"}), StatusCode::UNPROCESSABLE_ENTITY)]
#[case::gemini_estimate(json!({"model": "gemini-4-carbon", "mode": "estimate", "text": "hi"}), StatusCode::OK)]
#[case::gemini_messages_stay_local(json!({"model": "gemini-4-carbon", "messages": [{"role":"user","content":"hi"}]}), StatusCode::OK)]
#[case::local_tokenizer(json!({"model": "gpt-4o", "text": "hi"}), StatusCode::OK)]
#[case::codestral_exact(json!({"model": "codestral-2508", "mode": "exact", "text": "hi"}), StatusCode::UNPROCESSABLE_ENTITY)]
#[case::codestral_estimate(json!({"model": "codestral-2508", "mode": "estimate", "text": "hi"}), StatusCode::OK)]
#[case::file_pin(json!({"model": "org/pinned", "text": "private text"}), StatusCode::OK)]
#[case::count_match(json!({"model": "gpt-6.3-astra", "text": "hi"}), StatusCode::OK)]
#[case::count_match_exact(json!({"model": "gpt-6.3-astra", "mode": "exact", "text": "hi"}), StatusCode::UNPROCESSABLE_ENTITY)]
#[case::local_estimator(json!({"model": "claude-sonnet-5-5", "text": "hi"}), StatusCode::OK)]
#[case::exact_mode(json!({"model": "gpt-api", "mode": "exact", "text": "hi"}), StatusCode::UNPROCESSABLE_ENTITY)]
#[case::estimate_mode(json!({"model": "gpt-api", "mode": "estimate", "text": "hi"}), StatusCode::OK)]
#[case::no_framing(json!({"model": "uncalibrated", "text": "hi"}), StatusCode::UNPROCESSABLE_ENTITY)]
#[case::too_many_texts(json!({"model": "gpt-api", "texts": vec!["hi"; 33]}), StatusCode::BAD_REQUEST)]
#[case::named_message(json!({"model": "gpt-api", "messages": [{"role": "user", "name": "a", "content": "hi"}]}), StatusCode::UNPROCESSABLE_ENTITY)]
#[case::known_but_unsupported(json!({"model": "unsupported", "text": "hi"}), StatusCode::OK)]
#[case::unknown(json!({"model": "no-such-model", "text": "hi"}), StatusCode::OK)]
#[tokio::test]
async fn other_requests_never_reach_the_provider(
    #[future(awt)] server: Server,
    #[case] body: Value,
    #[case] expected: StatusCode,
) {
    let (status, _) = request(&server.app, body).await;
    assert_eq!(status, expected);
    assert!(server.bodies().is_empty());
}

#[rstest]
#[tokio::test]
async fn object_roles_are_rejected_before_gemini_counting(#[future(awt)] server: Server) {
    let body = json!({"contents":[{"role":{"model":null},"parts":[{"text":"Hello"}]}]});
    for version in ["v1", "v1beta"] {
        let path = format!("/{version}/models/gemini-4-carbon:countTokens");
        let (status, _, reply) = post_json(&server.app, &path, body.clone(), &[]).await;
        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
        assert_eq!(reply["error"]["status"], "INVALID_ARGUMENT");
    }
    assert!(server.bodies().is_empty());
}

#[rstest]
#[tokio::test]
async fn provider_request_uses_the_pinned_file_locally(#[future(awt)] server: Server) {
    let body = json!({"model": "org/pinned", "input": "private text"});
    let (status, headers, _) =
        post_json(&server.app, "/v1/responses/input_tokens", body, &[]).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(headers["x-token-count-engine"], "huggingface");
    assert!(server.bodies().is_empty());
}

#[tokio::test]
async fn nothing_is_sent_unless_the_fallback_is_enabled() {
    let server = start(false, StatusCode::OK, json!({"input_tokens": 20})).await;
    let (status, reply) = request(
        &server.app,
        json!({"model": "gemini-4-carbon", "text": "hi"}),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(reply["fallback"], "no_estimator");
    let (status, reply) = request(&server.app, json!({"model": "gpt-api", "text": "hi"})).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(reply["fallback"], "no_estimator");
    let body = json!({"model": "gpt-api", "input": "hi"});
    let (status, headers, reply) =
        post_json(&server.app, "/v1/responses/input_tokens", body, &[]).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(headers["x-token-count-engine"], "estimate");
    assert!(reply["input_tokens"].as_u64().unwrap() > 0);
    assert!(server.bodies().is_empty());
}

#[tokio::test]
async fn gemini_subtracts_framing_once_per_nonempty_text() {
    let server = start(true, StatusCode::OK, json!({"totalTokens": 38})).await;
    let (status, reply) = request(
        &server.app,
        json!({"model": "gemini-4-carbon", "texts": ["hello", "", "world"]}),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        reply,
        json!({"tokenizer":"gemini","engine":"api","mode":"estimate","count":8,"fallback":null})
    );
    let requests = server.requests.lock().unwrap();
    assert_eq!(requests.len(), 2);
    for ((headers, body), text) in requests.iter().zip(["hello", "world"]) {
        assert_eq!(headers["x-goog-api-key"], "gemini-key");
        assert_eq!(
            body,
            &json!({"contents":[{"role":"user","parts":[{"text":text}]}]})
        );
    }
}

#[rstest]
#[tokio::test]
async fn provider_bodies_are_forwarded_without_generation_fields(#[future(awt)] server: Server) {
    let image =
        json!({"type": "image", "source": {"type": "url", "url": "https://example.com/a.png"}});
    let counted = json!({
        "model": "claude-api",
        "messages": [{"role": "user", "content": [image]}],
        "tool_choice": {"type": "auto"},
    });
    let mut body = counted.clone();
    for field in ["max_tokens", "stop_sequences", "stream", "top_k", "top_p"] {
        body[field] = Value::Null;
    }
    let headers = [
        ("anthropic-version", "2024-01-01"),
        ("anthropic-version", "2025-01-01"),
        ("anthropic-beta", "a "),
        ("anthropic-beta", " b"),
    ];
    let (status, reply_headers, reply) =
        post_json(&server.app, "/v1/messages/count_tokens", body, &headers).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(reply, json!({"input_tokens": 20}));
    assert_eq!(reply_headers["x-token-count-engine"], "api");
    let requests = server.requests.lock().unwrap();
    let (sent, body) = &requests[0];
    assert_eq!(*body, counted);
    assert_eq!(sent["x-api-key"], "anthropic-key");
    assert_eq!(sent["anthropic-version"], "2024-01-01");
    assert_eq!(sent["anthropic-beta"], "a,b");
}

#[rstest]
#[tokio::test]
async fn escaped_keys_are_decoded_before_filtering_and_forwarding(#[future(awt)] server: Server) {
    let body = r#"{"\u006dodel":"gpt-api","input":"hi","str\u0065am":true,"extra":{"a":1}}"#;
    let request = Request::post("/v1/responses/input_tokens")
        .header("content-type", "application/json")
        .body(Body::from(body))
        .unwrap();
    let (status, headers, reply) = common::post(&server.app, request).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(headers["x-token-count-engine"], "api");
    assert_eq!(
        reply,
        json!({"object": "response.input_tokens", "input_tokens": 20})
    );
    assert_eq!(
        server.bodies(),
        [json!({"model": "gpt-api", "input": "hi", "extra": {"a": 1}})]
    );
}

#[rstest]
#[case::fallback("/v1/messages/count_tokens")]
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
    assert!(server.bodies().is_empty());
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
    assert!(server.bodies().is_empty());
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
    assert!(server.bodies().is_empty());
}

#[rstest]
#[tokio::test]
async fn leading_system_messages_become_the_anthropic_system_prompt(#[future(awt)] server: Server) {
    let messages = json!([{"role": "system", "content": "s"}, {"role": "user", "content": "hi"}]);
    let (status, _) = request(
        &server.app,
        json!({"model": "claude-api", "messages": messages}),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        server.bodies(),
        [json!({
            "model": "claude-api",
            "system": [{"type": "text", "text": "s"}],
            "messages": [{"role": "user", "content": "hi"}],
        })]
    );
}

#[rstest]
#[case::rejected(
    StatusCode::BAD_REQUEST,
    StatusCode::BAD_REQUEST,
    "the provider rejected the request: why"
)]
#[case::bad_key(
    StatusCode::UNAUTHORIZED,
    StatusCode::SERVICE_UNAVAILABLE,
    "the provider could not count the request"
)]
#[case::rate_limited(
    StatusCode::TOO_MANY_REQUESTS,
    StatusCode::SERVICE_UNAVAILABLE,
    "the provider could not count the request"
)]
#[tokio::test]
async fn only_errors_about_the_request_are_passed_on(
    #[case] upstream: StatusCode,
    #[case] expected: StatusCode,
    #[case] message: &str,
) {
    let server = start(true, upstream, json!({"error": {"message": "why"}})).await;
    let (status, body) = request(&server.app, json!({"model": "gpt-api", "text": "hi"})).await;
    assert_eq!(status, expected);
    assert_eq!(body, json!({"error": message}));
}
