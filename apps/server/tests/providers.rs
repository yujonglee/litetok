mod common;

use std::{sync::Arc, time::Duration};

use axum::{
    http::{HeaderMap, StatusCode},
    routing::post,
    Json, Router,
};
use common::{post_json, server, state};
use rstest::rstest;
use serde_json::{json, Value};
use stopdividingbyfour_registry::ModelCatalog;
use stopdividingbyfour_server::{router, App, HfCache, UpstreamConfig};
use stopdividingbyfour_tokenizers::tiktoken;
use tempfile::TempDir;
use tokio::net::TcpListener;

const CHAT_COUNT: &str = "/v1/chat/completions/input_tokens";
const MISTRAL_PASSTHROUGH: &str = "/v1/passthrough/mistral/responses/input_tokens";
// One second of mono 8-bit PCM at 10 Hz.
const WAV: &str = "UklGRi4AAABXQVZFZm10IBAAAAABAAEACgAAAAoAAAABAAgAZGF0YQoAAACAgICAgICAgICA";

#[rstest]
#[case::auto("auto", "tiktoken")]
#[case::exact("exact", "tiktoken")]
#[case::estimate("estimate", "estimate")]
#[tokio::test]
async fn chat_counts_each_clip_alongside_text_and_images(
    server: (Router, TempDir),
    #[case] mode: &str,
    #[case] engine: &str,
) {
    use stopdividingbyfour::AudioCounter;

    let (app, _dir) = server;
    let model = "gpt-4o-audio-preview";
    let text = json!({"type": "text", "text": "Describe this."});
    let image = json!({"type": "image_url", "image_url": {
        "url": "data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJ",
        "detail": "low"
    }});
    let audio = json!({"type": "input_audio", "input_audio": {"format": "wav", "data": WAV}});
    let mut counts = Vec::new();
    for content in [json!([text]), json!([text, audio, image, audio])] {
        let (status, headers, body) = post_json(
            &app,
            CHAT_COUNT,
            json!({"model": model, "messages": [{"role": "user", "content": content}]}),
            &[("x-token-count-mode", mode)],
        )
        .await;
        assert_eq!(status, StatusCode::OK, "{body}");
        assert_eq!(headers["x-token-count-engine"], engine);
        assert_eq!(body["object"], "chat.completion.input_tokens");
        counts.push(body["input_tokens"].as_u64().unwrap() as usize);
    }
    let counter = AudioCounter::from_model(model).unwrap();
    assert_eq!(counts[1] - counts[0], 85 + 2 * counter.count_ms(1000));
}

#[rstest]
#[tokio::test]
async fn chat_respects_explicit_audio_bindings(state: (Arc<App>, TempDir)) {
    use stopdividingbyfour::{AudioCounter, ModelSpec};

    let (app, _dir) = state;
    let audio = AudioCounter::from_model("gemini-2.5-flash").unwrap();
    let registry = move |id: &str| -> Result<_, ()> {
        let spec = ModelSpec::text("o200k_base").unwrap();
        Ok(Some(if id == "my-model" {
            spec.with_audio(audio.id())
        } else {
            spec
        }))
    };
    let app = router(Arc::new(
        Arc::into_inner(app).unwrap().with_registry(registry),
    ));
    let body = |model| {
        json!({"model": model, "messages": [{"role": "user", "content": [
            {"type": "input_audio", "input_audio": {"format": "wav", "data": WAV}}
        ]}]})
    };
    let (status, _, result) = post_json(&app, CHAT_COUNT, body("my-model"), &[]).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(result["input_tokens"], 7 + audio.count_ms(1000));
    let (status, _, result) = post_json(&app, CHAT_COUNT, body("gpt-4o-audio-preview"), &[]).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(
        result["error"]["message"],
        "audio cannot be counted for this model"
    );
}

#[rstest]
#[case::missing_data(json!({"format": "wav"}), "invalid_json")]
#[case::invalid_base64(json!({"format": "wav", "data": "%%%"}), "unsupported_content")]
#[case::wrong_format(json!({"format": "mp3", "data": WAV}), "unsupported_content")]
#[case::unsupported_format(json!({"format": "flac", "data": WAV}), "unsupported_content")]
#[tokio::test]
async fn chat_rejects_uncountable_audio(
    server: (Router, TempDir),
    #[case] input_audio: Value,
    #[case] code: &str,
) {
    let (app, _dir) = server;
    let body = json!({"model": "gpt-4o-audio-preview", "messages": [{"role": "user", "content": [
        {"type": "text", "text": "Listen."},
        {"type": "input_audio", "input_audio": input_audio}
    ]}]});
    let (status, _, result) = post_json(&app, CHAT_COUNT, body, &[]).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(result["error"]["code"], code);
    if code == "unsupported_content" {
        assert!(result["error"]["message"]
            .as_str()
            .unwrap()
            .starts_with("messages[0].content[1]:"));
    }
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
    let encoding = tiktoken("o200k_base").unwrap();
    let text = encoding.encode_ordinary("Tell me a joke.").len();
    let role = encoding.encode_ordinary("user").len();
    let framing = 3 + 3;
    assert_eq!(
        body,
        json!({"object": "response.input_tokens", "input_tokens": text + role + framing})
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
async fn one_claude_message_counts_the_same_in_every_shape(server: (Router, TempDir)) {
    let (app, _dir) = server;
    let model = "claude-sonnet-5-5";
    let expected = stopdividingbyfour::request_estimator(model)
        .unwrap()
        .estimate("Hello, Claude")
        .unwrap();

    for content in [
        json!("Hello, Claude"),
        json!([{"type": "text", "text": "Hello, Claude"}]),
    ] {
        let body = json!({"model": model, "messages": [{"role": "user", "content": content}]});
        let (_, _, body) = post_json(&app, "/v1/messages/count_tokens", body, &[]).await;
        assert_eq!(body["input_tokens"], expected);
    }

    let native = [
        json!({"model": model, "text": "Hello, Claude"}),
        json!({"model": model, "messages": [{"role": "user", "content": "Hello, Claude"}]}),
    ];
    for body in native {
        let (_, _, body) = post_json(&app, "/count", body, &[]).await;
        assert_eq!(body["count"], expected);
    }

    for (texts, count) in [
        (json!([]), 0),
        (json!(["Hello, Claude", "", "Hello, Claude"]), 2 * expected),
    ] {
        let (_, _, body) =
            post_json(&app, "/count", json!({"model": model, "texts": texts}), &[]).await;
        assert_eq!(body["count"], count);
    }
}

#[rstest]
#[case::exact("exact", "tiktoken")]
#[case::estimate("estimate", "estimate")]
#[tokio::test]
async fn inline_images_are_counted_with_every_engine(
    server: (Router, TempDir),
    #[case] mode: &str,
    #[case] engine: &str,
) {
    use stopdividingbyfour::{ImageInput, Model};

    let (app, _dir) = server;
    let model = "gpt-4o";
    let text = json!({"type": "input_text", "text": "What is this?"});
    // The first bytes of a 1x1 PNG, through its dimensions.
    let image = json!({
        "type": "input_image",
        "image_url": "data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJ",
    });
    let mut counts = Vec::new();
    for content in [json!([text]), json!([text, image])] {
        let (status, headers, body) = post_json(
            &app,
            "/v1/responses/input_tokens",
            json!({"model": model, "input": [{"role": "user", "content": content}]}),
            &[("x-token-count-mode", mode)],
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(headers["x-token-count-engine"], engine);
        counts.push(body["input_tokens"].as_u64().unwrap() as usize);
    }
    let expected = Model::from_id(model)
        .unwrap()
        .count_image(ImageInput::new(1, 1).unwrap())
        .unwrap();
    assert_eq!(counts[1] - counts[0], expected);
}

const PROVIDER_ERROR: &str = "the provider could not count the request";

fn openai_provider_error() -> Value {
    json!({"error": {"type": "api_error", "code": "provider_unavailable", "message": PROVIDER_ERROR}})
}

#[rstest]
#[case::openai("/v1/passthrough/responses/input_tokens", openai_provider_error())]
#[case::mistral(MISTRAL_PASSTHROUGH, openai_provider_error())]
#[case::grok("/v1/passthrough/tokenize-text", json!({"error": PROVIDER_ERROR}))]
#[case::anthropic(
    "/v1/passthrough/messages/count_tokens",
    json!({"type": "error", "error": {"type": "api_error", "message": PROVIDER_ERROR}})
)]
#[case::gemini(
    "/v1beta/passthrough/models/gemini-2.5-flash:countTokens",
    json!({"error": {"code": 503, "status": "UNAVAILABLE", "message": PROVIDER_ERROR}})
)]
#[tokio::test]
async fn passthrough_reports_provider_outage(
    state: (Arc<App>, TempDir),
    #[case] path: &str,
    #[case] expected: Value,
) {
    // Reserve a port without listening so connections are refused.
    let socket = tokio::net::TcpSocket::new_v4().unwrap();
    socket.bind("127.0.0.1:0".parse().unwrap()).unwrap();
    let upstream = Some(UpstreamConfig {
        base_url: format!("http://{}", socket.local_addr().unwrap()),
        api_key: "test-key".into(),
        anthropic_version: None,
    });
    let (mut state, _dir) = state;
    let app = Arc::get_mut(&mut state).unwrap();
    app.openai_upstream = upstream.clone();
    app.mistral_upstream = upstream.clone();
    app.grok_upstream = upstream.clone();
    app.anthropic_upstream = upstream.clone();
    app.gemini_upstream = upstream;

    let (status, _, body) = post_json(&router(state), path, json!({}), &[]).await;
    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE);
    assert_eq!(body, expected);
}

#[rstest]
#[tokio::test]
async fn passthrough_does_not_follow_provider_redirects(state: (Arc<App>, TempDir)) {
    use std::sync::atomic::{AtomicBool, Ordering};

    let hit = Arc::new(AtomicBool::new(false));
    let target = hit.clone();
    let upstream = Router::new()
        .route(
            "/v1/messages/count_tokens",
            post(|| async { (StatusCode::FOUND, [("location", "/target")]) }),
        )
        .route(
            "/target",
            axum::routing::any(move || async move {
                target.store(true, Ordering::SeqCst);
            }),
        );
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let (mut state, _dir) = state;
    Arc::get_mut(&mut state).unwrap().anthropic_upstream = Some(UpstreamConfig {
        base_url: format!("http://{}", listener.local_addr().unwrap()),
        api_key: "test-anthropic-key".into(),
        anthropic_version: None,
    });
    let task = tokio::spawn(async move { axum::serve(listener, upstream).await.unwrap() });
    let path = "/v1/passthrough/messages/count_tokens";
    let (status, headers, _) = post_json(&router(state), path, json!({}), &[]).await;
    task.abort();
    assert!(!hit.load(Ordering::SeqCst));
    assert_eq!(status, StatusCode::FOUND);
    assert!(!headers.contains_key("location"));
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

    let (status, _, _) = post_json(
        &app,
        "/v1/passthrough/tokenize-text",
        json!({"model": "grok-build-latest", "text": "hi"}),
        &[],
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);

    let mock_upstream = Router::new()
        .route(
            "/v1/tokenize-text",
            post(|headers: HeaderMap, Json(body): Json<Value>| async move {
                assert_eq!(headers["authorization"], "Bearer test-grok-key");
                assert_eq!(body["model"], "grok-build-latest");
                if body["text"] == "limited" {
                    return (
                        StatusCode::TOO_MANY_REQUESTS,
                        Json(json!({"error": "limited"})),
                    );
                }
                assert_eq!(body["text"], "hi");
                (
                    StatusCode::OK,
                    Json(json!({"token_ids": [{"token_id": 42, "token_bytes": [104, 105]}]})),
                )
            }),
        )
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
    let cache = HfCache::new(dir.path().into(), 1024, Duration::from_secs(60), 2);
    let base_url = format!("http://{addr}");
    let configured = router(Arc::new(
        App::new(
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
                base_url: base_url.clone(),
                api_key: "test-anthropic-key".into(),
                anthropic_version: Some("2023-06-01".into()),
            }),
        )
        .unwrap()
        .with_grok_upstream(Some(UpstreamConfig {
            base_url,
            api_key: "test-grok-key".into(),
            anthropic_version: None,
        })),
    ));

    let (status, headers, body) = post_json(
        &configured,
        "/v1/passthrough/tokenize-text",
        json!({"model": "grok-build-latest", "text": "hi"}),
        &[("authorization", "Bearer ignored")],
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(headers["x-token-count-engine"], "passthrough");
    assert_eq!(
        body,
        json!({"token_ids": [{"token_id": 42, "token_bytes": [104, 105]}]})
    );

    let (status, _, body) = post_json(
        &configured,
        "/v1/passthrough/tokenize-text",
        json!({"model": "grok-build-latest", "text": "limited"}),
        &[],
    )
    .await;
    assert_eq!(status, StatusCode::TOO_MANY_REQUESTS);
    assert_eq!(body, json!({"error": "limited"}));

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

    let (status, _, _) = post_json(&configured, MISTRAL_PASSTHROUGH, json!({}), &[]).await;
    assert_eq!(status, StatusCode::NOT_FOUND);

    task.abort();
}

#[rstest]
#[tokio::test]
async fn mistral_passthrough_uses_its_own_key_and_preserves_upstream_replies(
    state: (Arc<App>, TempDir),
) {
    let (mut state, _dir) = state;
    let upstream = Router::new().route(
        "/v1/responses/input_tokens",
        post(|headers: HeaderMap, Json(body): Json<Value>| async move {
            assert_eq!(headers["authorization"], "Bearer test-mistral-key");
            assert_eq!(body["model"], "mistral-large-4");
            if body.get("input").is_none() {
                return (
                    StatusCode::UNPROCESSABLE_ENTITY,
                    Json(json!({"detail": "missing input"})),
                );
            }
            assert_eq!(body["input"], "Hello, Mistral");
            assert_eq!(body["instructions"], "Be brief");
            (StatusCode::OK, Json(json!({"input_tokens": 42})))
        }),
    );
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let task = tokio::spawn(async move {
        let _ = axum::serve(listener, upstream).await;
    });
    Arc::get_mut(&mut state).unwrap().mistral_upstream = Some(UpstreamConfig {
        base_url: format!("http://{addr}/"),
        api_key: "test-mistral-key".into(),
        anthropic_version: None,
    });
    let app = router(state);
    let body =
        json!({"model": "mistral-large-4", "input": "Hello, Mistral", "instructions": "Be brief"});
    let (status, _, _) = post_json(
        &app,
        "/v1/passthrough/responses/input_tokens",
        body.clone(),
        &[],
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);

    let (status, headers, result) = post_json(
        &app,
        MISTRAL_PASSTHROUGH,
        body,
        &[("authorization", "Bearer caller-key")],
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(headers["x-token-count-engine"], "passthrough");
    assert_eq!(result, json!({"input_tokens": 42}));

    let (status, headers, result) = post_json(
        &app,
        MISTRAL_PASSTHROUGH,
        json!({"model": "mistral-large-4"}),
        &[],
    )
    .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(headers["content-type"], "application/json");
    assert_eq!(result, json!({"detail": "missing input"}));
    task.abort();
}

#[rstest]
#[tokio::test]
async fn gemini_passthrough_only_forwards_count_tokens(state: (Arc<App>, TempDir)) {
    let (app, _dir) = state;
    let unconfigured = router(app.clone());
    let path = "/v1beta/passthrough/models/gemini-2.5-flash:countTokens";
    let request = json!({"contents": [{"parts": [
        {"text": "Describe this."},
        {"fileData": {"mimeType": "video/mp4", "fileUri": "files/example"}}
    ]}]});
    let (status, _, _) = post_json(&unconfigured, path, request.clone(), &[]).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    drop(unconfigured);

    let expected = request.to_string();
    let mock = Router::new()
        .route(
            "/v1beta/models/gemini-2.5-flash:countTokens",
            post(
                move |headers: HeaderMap, uri: axum::http::Uri, body: String| async move {
                    assert_eq!(headers["x-goog-api-key"], "test-gemini-key");
                    assert!(!headers.contains_key("authorization"));
                    assert!(uri.query().is_none());
                    assert_eq!(body, expected);
                    Json(json!({"totalTokens": 42, "promptTokensDetails": [
                        {"modality": "VIDEO", "tokenCount": 38}
                    ]}))
                },
            ),
        )
        .route(
            "/v1/models/other-model:countTokens",
            post(|| async {
                (
                    StatusCode::TOO_MANY_REQUESTS,
                    [("content-type", "application/json; charset=utf-8")],
                    r#"{"error":{"code":429,"status":"RESOURCE_EXHAUSTED"}}"#,
                )
            }),
        );
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let task = tokio::spawn(async move { axum::serve(listener, mock).await.unwrap() });
    let configured = router(Arc::new(
        Arc::into_inner(app)
            .unwrap()
            .with_gemini_upstream(Some(UpstreamConfig {
                base_url: format!("http://{addr}/"),
                api_key: "test-gemini-key".into(),
                anthropic_version: None,
            })),
    ));
    let (status, headers, body) = post_json(
        &configured,
        &format!("{path}?key=caller"),
        request,
        &[
            ("x-goog-api-key", "caller"),
            ("authorization", "Bearer caller"),
        ],
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(headers["x-token-count-engine"], "passthrough");
    assert_eq!(body["totalTokens"], 42);
    assert_eq!(body["promptTokensDetails"][0]["tokenCount"], 38);

    let (status, headers, body) = post_json(
        &configured,
        "/v1/passthrough/models/other-model:countTokens",
        json!({"generateContentRequest": {"contents": []}}),
        &[],
    )
    .await;
    assert_eq!(status, StatusCode::TOO_MANY_REQUESTS);
    assert_eq!(headers["content-type"], "application/json; charset=utf-8");
    assert_eq!(body["error"]["status"], "RESOURCE_EXHAUSTED");

    for operation in [
        "gemini:generateContent",
        ":countTokens",
        "a%2Fb:countTokens",
        "a%3Fb:countTokens",
        "a%3AgenerateContent:countTokens",
    ] {
        let uri = format!("/v1beta/passthrough/models/{operation}");
        let (status, headers, _) = post_json(&configured, &uri, json!({}), &[]).await;
        assert!(status.is_client_error());
        assert!(!headers.contains_key("x-token-count-engine"));
    }
    task.abort();
}
