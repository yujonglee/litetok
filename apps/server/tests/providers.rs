mod common;

use std::sync::Arc;

use axum::{
    body::Body,
    http::{HeaderMap, Request, StatusCode},
    routing::post,
    Json, Router,
};
use common::{post_json, record, serve, server, state, upstream, Requests};
use rstest::rstest;
use serde_json::{json, Value};
use stopdividingbyfour_registry::ModelCatalog;
use stopdividingbyfour_server::{router, App, Upstreams};
use stopdividingbyfour_tokenizers::tiktoken;
use tempfile::TempDir;

const CHAT_COUNT: &str = "/v1/chat/completions/input_tokens";

#[rstest]
#[tokio::test]
async fn unlisted_models_use_local_estimates(server: (Router, TempDir)) {
    let (app, _dir) = server;
    let chat = json!({"model":"unlisted", "messages":[{"role":"user","content":"Hello"}]});
    let input = json!({"model":"unlisted", "input":"Hello"});
    for (path, body) in [
        (CHAT_COUNT, chat.clone()),
        ("/v1/messages/count_tokens", chat),
        ("/v1/responses/input_tokens", input),
    ] {
        let (status, headers, reply) = post_json(&app, path, body.clone(), &[]).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(headers["x-token-count-engine"], "estimate");
        assert!(reply["input_tokens"].as_u64().unwrap() > 0);
        let (status, _, _) = post_json(&app, path, body, &[("x-token-count-mode", "exact")]).await;
        assert_eq!(status, StatusCode::NOT_FOUND);
    }
    for version in ["v1", "v1beta"] {
        let path = format!("/{version}/models/gemini-unlisted:countTokens");
        let body = json!({"contents":[{"parts":[{"text":"Hello"}]}]});
        let (status, _, reply) = post_json(&app, &path, body, &[]).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(reply["totalTokens"], 2);
    }
}

#[tokio::test]
async fn gemini_counts_use_the_selected_catalog_for_aliases_and_overrides() {
    let dir = tempfile::tempdir().unwrap();
    let families = dir.path().join("unknown");
    std::fs::create_dir(&families).unwrap();
    let manifest = std::fs::read_to_string(ModelCatalog::bundled_dir().join("unknown/gemini.toml"))
        .unwrap()
        .replace("gemini-helium", "custom-gemini")
        .replace("first_user = 34", "first_user = 17");
    std::fs::write(families.join("gemini.toml"), manifest).unwrap();
    let catalog = ModelCatalog::read(dir.path()).unwrap();
    let app = router(Arc::new(common::app(catalog, &dir)));
    for model in ["gemini-4-carbon", "custom-gemini"] {
        let chat = json!({"model":model, "messages":[{"role":"user","content":"Hello"}]});
        let (_, _, native) = post_json(&app, "/count", chat, &[]).await;
        assert_eq!(native["count"], 18, "{native}");
        let path = format!("/v1/models/{model}:countTokens");
        let body = json!({"contents":[{"parts":[{"text":"Hello"}]}]});
        let (_, _, reply) = post_json(&app, &path, body, &[]).await;
        assert_eq!(reply["totalTokens"], native["count"], "{reply}");
    }
}

#[rstest]
#[case("gemini-2.5-pro", "no_estimator")]
#[case("gemini-unlisted", "unknown_model")]
#[tokio::test]
async fn unmeasured_gemini_messages_share_the_count_tokens_frame(
    server: (Router, TempDir),
    #[case] model: &str,
    #[case] fallback: &str,
) {
    let (app, _dir) = server;
    let path = format!("/v1/models/{model}:countTokens");
    let body = json!({"contents":[{"parts":[{"text":"Hello"}]}]});
    let (_, _, gemini) = post_json(&app, &path, body, &[]).await;
    assert_eq!(gemini["totalTokens"], 2);
    for mode in ["estimate", "auto"] {
        let body =
            json!({"model":model,"mode":mode,"messages":[{"role":"user","content":"Hello"}]});
        let (_, _, native) = post_json(&app, "/count", body, &[]).await;
        assert_eq!(native["count"], gemini["totalTokens"], "{native}");
        assert_eq!(native["fallback"], fallback);
    }
}

#[rstest]
#[case("gemini-4-carbon", 35, 53)]
#[case("gemini-3.8-flash", 2, 7)]
#[tokio::test]
async fn local_gemini_messages_use_the_same_frame_as_count_tokens(
    server: (Router, TempDir),
    #[case] model: &str,
    #[case] single: usize,
    #[case] total: usize,
) {
    let (app, _dir) = server;
    let user = json!({"role":"user","content":"Hello"});
    let (_, _, reply) = post_json(
        &app,
        "/count",
        json!({"model": model, "messages": [user]}),
        &[],
    )
    .await;
    assert_eq!(reply["count"], single);
    assert_eq!(reply["fallback"], "no_estimator");
    let chat = json!({"model": model, "mode":"estimate", "messages": [
        {"role":"system","content":"Hello"}, user, {"role":"assistant","content":"Hello"}, user
    ]});
    let (_, _, reply) = post_json(&app, "/count", chat, &[]).await;
    assert_eq!(reply["count"], total);
    let part = json!({"text":"Hello"});
    let body = json!({"generateContentRequest":{
        "model":format!("models/{model}"),
        "generationConfig":{"temperature":0.4,"maxOutputTokens":100},
        "systemInstruction":{"parts":[part]},
        "contents":[{"role":"user","parts":[part]}, {"role":"model","parts":[part]}, {"role":"user","parts":[part]}]
    }});
    for version in ["v1", "v1beta"] {
        let path = format!("/{version}/models/{model}:countTokens");
        let (status, headers, reply) = post_json(&app, &path, body.clone(), &[]).await;
        assert_eq!(status, StatusCode::OK, "{reply}");
        assert_eq!(headers["x-token-count-engine"], "estimate");
        assert_eq!(reply, json!({"totalTokens": total}));
        let (status, _, reply) = post_json(
            &app,
            &path,
            body.clone(),
            &[("x-token-count-mode", "exact")],
        )
        .await;
        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
        assert_eq!(reply["error"]["status"], "INVALID_ARGUMENT");
        assert_eq!(reply["error"]["code"], 422);
    }
}

#[rstest]
#[case::control(json!({"contents":[{"parts":[{"text":"Hello"}]}]}))]
#[case::direct(json!({"generateContentRequest":null,"contents":[{"parts":[{"text":"Hello"}]}]}))]
#[case::wrapped(json!({"contents":null,"generateContentRequest":{"contents":[{"parts":[{"text":"Hello"}]}]}}))]
#[case::tools(json!({"generateContentRequest":{"tools":null,"contents":[{"parts":[{"text":"Hello"}]}]}}))]
#[case::inline(json!({"contents":[{"parts":[{"text":"Hello","inlineData":null}]}]}))]
#[case::aliases(json!({"generate_content_request":null,"contents":[{"role":null,"parts":[{"text":"Hello","inline_data":null}]}]}))]
#[tokio::test]
async fn gemini_null_fields_count_like_omissions(server: (Router, TempDir), #[case] body: Value) {
    let (app, _dir) = server;
    for version in ["v1", "v1beta"] {
        let path = format!("/{version}/models/gemini-4-carbon:countTokens");
        let (status, _, reply) = post_json(&app, &path, body.clone(), &[]).await;
        assert_eq!(status, StatusCode::OK, "{reply}");
        assert_eq!(reply, json!({"totalTokens":35}));
    }
}

#[rstest]
#[case(json!({"responseMimeType":"application/json"}))]
#[case(json!({"responseSchema":{"type":"OBJECT"}}))]
#[case(json!({"responseJsonSchema":{"type":"object"}}))]
#[case(json!({"response_json_schema":{"type":"object"}}))]
#[tokio::test]
async fn structured_output_requires_gemini_passthrough(
    server: (Router, TempDir),
    #[case] config: Value,
) {
    let (app, _dir) = server;
    let body = json!({"generateContentRequest":{
        "model":"models/gemini-4-carbon",
        "generationConfig":config,
        "contents":[{"parts":[{"text":"Hello"}]}]
    }});
    for version in ["v1", "v1beta"] {
        let path = format!("/{version}/models/gemini-4-carbon:countTokens");
        let (status, _, reply) = post_json(&app, &path, body.clone(), &[]).await;
        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{reply}");
        assert_eq!(reply["error"]["status"], "INVALID_ARGUMENT");
        assert!(reply["error"]["message"]
            .as_str()
            .unwrap()
            .contains("passthrough"));
    }
}

#[rstest]
#[case(json!([]))]
#[case(json!([{"role":"system","content":"hi"}]))]
#[case(json!([{"role":"user","content":"hi"},{"role":"system","content":"late"}]))]
#[case(json!([{"role":"tool","content":"hi"}]))]
#[case(json!([{"role":"user","name":"x","content":"hi"}]))]
#[tokio::test]
async fn gemini_rejects_unsupported_native_messages(
    server: (Router, TempDir),
    #[case] messages: Value,
) {
    let (app, _dir) = server;
    let body = json!({"model":"gemini-4-carbon", "messages":messages});
    let (status, _, _) = post_json(&app, "/count", body, &[]).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
}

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
#[case::chat(CHAT_COUNT, json!(["gpt-4o", [], null, null]))]
#[case::responses("/v1/responses/input_tokens", json!(["gpt-4o", "hi", null, null, null, null, null]))]
#[case::messages("/v1/messages/count_tokens", json!(["claude-api", null, [], null, null, null, null]))]
#[tokio::test]
async fn provider_routes_reject_positional_arrays(
    server: (Router, TempDir),
    #[case] path: &str,
    #[case] body: Value,
) {
    let (app, _dir) = server;
    let (status, _, reply) = post_json(&app, path, body, &[]).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(reply["error"]["type"], "invalid_request_error");
    assert_eq!(reply["error"]["message"], "invalid JSON request");
}

#[rstest]
#[tokio::test]
async fn wrong_content_type_returns_a_media_type_error(server: (Router, TempDir)) {
    let (app, _dir) = server;
    let request = Request::post(CHAT_COUNT)
        .header("content-type", "text/plain")
        .body(Body::from("{}"))
        .unwrap();
    let (status, _, reply) = common::post(&app, request).await;
    assert_eq!(status, StatusCode::UNSUPPORTED_MEDIA_TYPE);
    assert_eq!(
        reply,
        json!({"error": {
            "type": "invalid_request_error",
            "code": "unsupported_media_type",
            "message": "expected application/json"
        }})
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

#[tokio::test]
async fn raw_aliases_replace_bundled_role_and_tool_framing() {
    let dir = tempfile::tempdir().unwrap();
    let source = dir.path().join("sources.toml");
    std::fs::write(
        &source,
        r#"
        [[source]]
        kind = "alias"
        models = ["acme/test", "mistral-large-4", "codestral-2508", "gemini-4-carbon"]
        tokenizer = "cl100k_base"
    "#,
    )
    .unwrap();
    let catalog = ModelCatalog::read(ModelCatalog::bundled_dir())
        .unwrap()
        .with_sources(&source)
        .unwrap();
    let app = router(Arc::new(common::app(catalog, &dir)));
    let user = json!({"role":"user","content":"x"});
    let tool = json!({"type":"function","name":"a","parameters":{"type":"object"}});
    for mode in ["estimate", "exact"] {
        for model in [
            "acme/test",
            "mistral-large-4",
            "codestral-2508",
            "gemini-4-carbon",
        ] {
            for (path, body, field, expected) in [
                (
                    "/count",
                    json!({"model":model,"mode":mode,"text":"x"}),
                    "count",
                    1,
                ),
                (
                    "/count",
                    json!({"model":model,"mode":mode,"messages":[user]}),
                    "count",
                    8,
                ),
                (
                    CHAT_COUNT,
                    json!({"model":model,"messages":[user]}),
                    "input_tokens",
                    8,
                ),
                (
                    "/v1/responses/input_tokens",
                    json!({"model":model,"input":"x","tools":[tool]}),
                    "input_tokens",
                    if mode == "estimate" { 22 } else { 23 },
                ),
            ] {
                let (status, _, reply) =
                    post_json(&app, path, body, &[("x-token-count-mode", mode)]).await;
                assert_eq!(status, StatusCode::OK, "{reply}");
                assert_eq!(reply[field], expected, "{model} {path} {mode}");
            }
        }
    }
    let body = json!({"contents":[{"parts":[{"text":"Hello"}]}]});
    let (status, _, reply) =
        post_json(&app, "/v1/models/gemini-4-carbon:countTokens", body, &[]).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(reply["totalTokens"], 2);
}

#[rstest]
#[case("mistral-medium-3.5", 16)]
#[case("codestral-latest", 4)]
#[tokio::test]
async fn mistral_local_estimates_distinguish_text_and_user_turns(
    server: (Router, TempDir),
    #[case] model: &str,
    #[case] framed: usize,
) {
    let (app, _dir) = server;
    let user = json!({"role":"user","content":"x"});
    for (path, input, field, expected) in [
        ("/count", json!({"text":"x"}), "count", 1),
        ("/count", json!({"messages":[user]}), "count", framed),
        (
            CHAT_COUNT,
            json!({"messages":[user]}),
            "input_tokens",
            framed,
        ),
        (
            "/v1/responses/input_tokens",
            json!({"input":"x"}),
            "input_tokens",
            framed,
        ),
    ] {
        let mut body = input;
        body["model"] = json!(model);
        if path == "/count" {
            body["mode"] = json!("estimate");
        }
        let (status, headers, reply) =
            post_json(&app, path, body, &[("x-token-count-mode", "estimate")]).await;
        assert_eq!(status, StatusCode::OK, "{reply}");
        assert_eq!(headers["x-token-count-engine"], "estimate");
        assert_eq!(reply[field], expected);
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
#[case::training("claude-sonnet-5-5")]
#[case::shorter_framing("claude-opus-5")]
#[case::longer_framing("claude-opus-4-7")]
#[tokio::test]
async fn claude_messages_include_framing_and_raw_text_matches_the_sdk(
    server: (Router, TempDir),
    #[case] model: &str,
) {
    let (app, _dir) = server;
    let expected = stopdividingbyfour::request_model(model)
        .unwrap()
        .try_estimate_bytes(b"Hello, Claude")
        .unwrap();

    for content in [
        json!("Hello, Claude"),
        json!([{"type": "text", "text": "Hello, Claude"}]),
    ] {
        let body = json!({"model": model, "messages": [{"role": "user", "content": content}]});
        let (_, _, body) = post_json(&app, "/v1/messages/count_tokens", body, &[]).await;
        assert_eq!(body["input_tokens"], expected);
    }

    let messages =
        json!({"model": model, "messages": [{"role": "user", "content": "Hello, Claude"}]});
    let (_, _, body) = post_json(&app, "/count", messages, &[]).await;
    assert_eq!(body["count"], expected);

    let raw = stopdividingbyfour::estimate_text(model, "Hello, Claude").unwrap();
    let text = json!({"model": model, "text": "Hello, Claude"});
    let (_, _, body) = post_json(&app, "/count", text, &[]).await;
    assert_eq!(body["count"], raw.count);
    assert_eq!(body["estimator"], raw.estimator);
    assert_eq!(body["fallback"], "no_estimator");

    for (texts, count) in [
        (json!([]), 0),
        (json!(["Hello, Claude", "", "Hello, Claude"]), 2 * raw.count),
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
async fn passthrough_reports_provider_outage(#[case] path: &str, #[case] expected: Value) {
    // Reserve a port without listening so connections are refused.
    let socket = tokio::net::TcpSocket::new_v4().unwrap();
    socket.bind("127.0.0.1:0".parse().unwrap()).unwrap();
    let base_url = format!("http://{}", socket.local_addr().unwrap());
    let (app, _dir) = passthrough_app(Upstreams {
        openai: Some(upstream(&base_url, "test-openai-key")),
        mistral: Some(upstream(&base_url, "test-mistral-key")),
        grok: Some(upstream(&base_url, "test-grok-key")),
        anthropic: Some(upstream(&base_url, "test-anthropic-key")),
        gemini: Some(upstream(&base_url, "test-gemini-key")),
    });

    let (status, _, body) = post_json(&app, path, json!({}), &[]).await;
    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE);
    assert_eq!(body, expected);
}

#[tokio::test]
async fn passthrough_does_not_follow_provider_redirects() {
    use std::sync::atomic::{AtomicBool, Ordering};

    let hit = Arc::new(AtomicBool::new(false));
    let target = hit.clone();
    let mock = Router::new()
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
    let base_url = serve(mock).await;
    let (app, _dir) = passthrough_app(Upstreams {
        anthropic: Some(upstream(&base_url, "test-anthropic-key")),
        ..Default::default()
    });
    let path = "/v1/passthrough/messages/count_tokens";
    let (status, headers, _) = post_json(&app, path, json!({}), &[]).await;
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

    let requests = Requests::default();
    let mock = Router::new()
        .route(
            "/v1/tokenize-text",
            record(&requests, |body| {
                if body["text"] == "limited" {
                    return (StatusCode::TOO_MANY_REQUESTS, json!({"error": "limited"}));
                }
                (
                    StatusCode::OK,
                    json!({"token_ids": [{"token_id": 42, "token_bytes": [104, 105]}]}),
                )
            }),
        )
        .route(
            "/v1/responses/input_tokens",
            record(&requests, |_| {
                (
                    StatusCode::OK,
                    json!({"object": "response.input_tokens", "input_tokens": 77}),
                )
            }),
        )
        .route(
            "/v1/messages/count_tokens",
            record(&requests, |_| (StatusCode::OK, json!({"input_tokens": 88}))),
        );
    let base_url = serve(mock).await;
    let (configured, _dir) = passthrough_app(Upstreams {
        openai: Some(upstream(&base_url, "test-openai-key")),
        grok: Some(upstream(&base_url, "test-grok-key")),
        anthropic: Some(upstream(&base_url, "test-anthropic-key")),
        ..Default::default()
    });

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
        &[("anthropic-beta", "first"), ("anthropic-beta", "second")],
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(headers["x-token-count-engine"], "passthrough");
    assert_eq!(body, json!({"input_tokens": 88}));

    let (status, _, _) = post_json(&configured, MISTRAL_PASSTHROUGH, json!({}), &[]).await;
    assert_eq!(status, StatusCode::NOT_FOUND);

    let sent = requests.lock().unwrap();
    let [grok, limited, openai, anthropic] = sent.as_slice() else {
        panic!("expected four upstream requests, got {}", sent.len());
    };
    assert_eq!(grok.0["authorization"], "Bearer test-grok-key");
    assert_eq!(grok.1, json!({"model": "grok-build-latest", "text": "hi"}));
    assert_eq!(limited.0["authorization"], "Bearer test-grok-key");
    assert_eq!(limited.1["text"], "limited");
    assert_eq!(openai.0["authorization"], "Bearer test-openai-key");
    assert_eq!(openai.1, json!({"model": "gpt-4o", "input": "hi"}));
    assert_eq!(anthropic.0["x-api-key"], "test-anthropic-key");
    assert_eq!(anthropic.0["anthropic-version"], "2023-06-01");
    assert_eq!(anthropic.0["anthropic-beta"], "first,second");
    assert_eq!(
        anthropic.1,
        json!({"model": "claude-sonnet-4-6", "messages": []})
    );
}

fn passthrough_app(upstreams: Upstreams) -> (Router, TempDir) {
    let dir = tempfile::tempdir().unwrap();
    let catalog = ModelCatalog::read(ModelCatalog::bundled_dir()).unwrap();
    let mut app = common::app(catalog, &dir);
    app.upstreams = upstreams;
    (router(Arc::new(app)), dir)
}

#[tokio::test]
async fn mistral_passthrough_uses_its_own_key_and_preserves_upstream_replies() {
    let requests = Requests::default();
    let mock = Router::new().route(
        "/v1/responses/input_tokens",
        record(&requests, |body| {
            if body.get("input").is_none() {
                return (
                    StatusCode::UNPROCESSABLE_ENTITY,
                    json!({"detail": "missing input"}),
                );
            }
            (StatusCode::OK, json!({"input_tokens": 42}))
        }),
    );
    let base_url = serve(mock).await;
    let (app, _dir) = passthrough_app(Upstreams {
        mistral: Some(upstream(&format!("{base_url}/"), "test-mistral-key")),
        ..Default::default()
    });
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
        body.clone(),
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
    let sent = requests.lock().unwrap();
    let [valid, invalid] = sent.as_slice() else {
        panic!("expected two Mistral requests, got {}", sent.len());
    };
    assert_eq!(valid.0["authorization"], "Bearer test-mistral-key");
    assert_eq!(valid.1, body);
    assert_eq!(invalid.0["authorization"], "Bearer test-mistral-key");
    assert_eq!(invalid.1, json!({"model": "mistral-large-4"}));
}

#[rstest]
#[tokio::test]
async fn gemini_passthrough_only_forwards_count_tokens(server: (Router, TempDir)) {
    let (unconfigured, _dir) = server;
    let path = "/v1beta/passthrough/models/gemini-2.5-flash:countTokens";
    let request = json!({"contents": [{"parts": [
        {"text": "Describe this."},
        {"fileData": {"mimeType": "video/mp4", "fileUri": "files/example"}}
    ]}]});
    let (status, _, _) = post_json(&unconfigured, path, request.clone(), &[]).await;
    assert_eq!(status, StatusCode::NOT_FOUND);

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
    let base_url = serve(mock).await;
    let (configured, _dir) = passthrough_app(Upstreams {
        gemini: Some(upstream(&format!("{base_url}/"), "test-gemini-key")),
        ..Default::default()
    });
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
}
