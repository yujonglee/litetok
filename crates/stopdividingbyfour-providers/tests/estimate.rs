use rstest::rstest;
use serde_json::{json, Value};
use stopdividingbyfour_providers::{
    estimate_chat_completions, estimate_messages, estimate_responses, Error, Result,
};
use stopdividingbyfour_runtime::{request_estimator, ImageInput, Model, RequestEstimate};

const CLAUDE: &str = "claude-sonnet-5-5";
/// The first bytes of a 1x1 PNG, through its dimensions.
const PNG: &str = "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJ";

type Estimate = fn(&str) -> Result<RequestEstimate>;

fn png_tokens(model: &str) -> usize {
    Model::from_id(model)
        .unwrap()
        .count_image(ImageInput::new(1, 1).unwrap())
        .unwrap()
}

#[rstest]
#[case::text(json!("Hello, Claude"))]
#[case::block(json!([{"type": "text", "text": "Hello, Claude"}]))]
fn messages_matches_the_calibrated_estimator(#[case] content: Value) {
    let body = json!({
        "model": CLAUDE,
        "max_tokens": 1024,
        "messages": [{"role": "user", "content": content}],
    });
    let estimate = estimate_messages(&body.to_string()).unwrap();
    assert_eq!(
        Some(estimate.total()),
        request_estimator(CLAUDE).unwrap().estimate("Hello, Claude")
    );
    assert!(estimate.calibrated);
}

#[rstest]
#[case::system(json!({"system": "Be brief."}))]
#[case::tools(json!({"tools": [{"name": "f", "input_schema": {"type": "object"}}]}))]
#[case::thinking(json!({"thinking": {"type": "enabled", "budget_tokens": 1024}}))]
fn messages_outside_the_training_shape_are_not_calibrated(#[case] extra: Value) {
    let mut body = json!({"model": CLAUDE, "messages": [{"role": "user", "content": "Hi"}]});
    body.as_object_mut()
        .unwrap()
        .extend(extra.as_object().unwrap().clone());
    assert!(!estimate_messages(&body.to_string()).unwrap().calibrated);
}

#[rstest]
fn messages_counts_images_and_tool_results() {
    let image = json!({"type": "image", "source": {
        "type": "base64", "media_type": "image/png", "data": PNG,
    }});
    let body = json!({"model": CLAUDE, "messages": [
        {"role": "user", "content": [image, {"type": "text", "text": "What is this?"}]},
        {"role": "assistant", "content": [
            {"type": "thinking", "thinking": "Hm.", "signature": "s"},
            {"type": "tool_use", "id": "t", "name": "look", "input": {"at": "it"}},
        ]},
        {"role": "user", "content": [
            {"type": "tool_result", "tool_use_id": "t", "content": [image]},
        ]},
    ]});
    let estimate = estimate_messages(&body.to_string()).unwrap();
    assert_eq!(estimate.tokens.image, 2 * png_tokens(CLAUDE));
}

#[rstest]
fn chat_completions_counts_every_part() {
    let text = |s: &str| {
        Model::from_id("gpt-4o")
            .unwrap()
            .count_estimate(s)
            .unwrap()
            .text
    };
    let body = json!({"model": "gpt-4o", "messages": [
        {"role": "user", "name": "ana", "content": [
            {"type": "text", "text": "What is this?"},
            {"type": "image_url", "image_url": {"url": format!("data:image/png;base64,{PNG}")}},
        ]},
        {"role": "assistant", "content": null, "tool_calls": [
            {"id": "c", "type": "function", "function": {"name": "look", "arguments": "{}"}},
        ]},
    ]});
    let estimate = estimate_chat_completions(&body.to_string()).unwrap();
    let texts = ["user", "ana", "What is this?", "assistant", "look", "{}"];
    assert_eq!(
        estimate.tokens.text,
        texts.into_iter().map(text).sum::<usize>()
    );
    assert_eq!(estimate.tokens.image, png_tokens("gpt-4o"));
    assert_eq!(estimate.tokens.overhead, 2 * 3 + 1 + 3);
    assert!(!estimate.calibrated);
}

#[rstest]
fn responses_text_input_is_a_user_message() {
    let estimate = |input: Value| {
        let body = json!({"model": "gpt-4o", "instructions": "Be brief.", "input": input});
        estimate_responses(&body.to_string()).unwrap()
    };
    let text = estimate(json!("Hi there"));
    assert_eq!(
        text,
        estimate(json!([{"role": "user", "content": "Hi there"}]))
    );
    assert_eq!(
        text,
        estimate(json!([{"type": "message", "role": "user", "content": [
            {"type": "input_text", "text": "Hi there"},
        ]}]))
    );
}

#[rstest]
fn both_openai_shapes_agree() {
    let responses = json!({"model": "gpt-4o", "input": [
        {"role": "user", "content": "Weather?"},
        {"type": "function_call", "call_id": "c", "name": "get", "arguments": "{}"},
        {"type": "function_call_output", "call_id": "c", "output": "Sunny"},
    ]});
    let chat = json!({"model": "gpt-4o", "messages": [
        {"role": "user", "content": "Weather?"},
        {"role": "assistant", "tool_calls": [
            {"id": "c", "type": "function", "function": {"name": "get", "arguments": "{}"}},
        ]},
        {"role": "tool", "tool_call_id": "c", "content": "Sunny"},
    ]});
    assert_eq!(
        estimate_responses(&responses.to_string()).unwrap(),
        estimate_chat_completions(&chat.to_string()).unwrap()
    );
}

#[rstest]
#[case::image_url(
    estimate_messages,
    json!({"model": CLAUDE, "messages": [{"role": "user", "content": [
        {"type": "text", "text": "Hi"},
        {"type": "image", "source": {"type": "url", "url": "https://example.com/a.png"}},
    ]}]}),
    "messages[0].content[1]"
)]
#[case::document(
    estimate_messages,
    json!({"model": CLAUDE, "messages": [{"role": "user", "content": [
        {"type": "tool_result", "tool_use_id": "t", "content": [{"type": "document"}]},
    ]}]}),
    "messages[0].content[0].content[0]"
)]
#[case::audio(
    estimate_chat_completions,
    json!({"model": "gpt-4o", "messages": [{"role": "user", "content": [
        {"type": "input_audio", "input_audio": {"data": "AAAA", "format": "wav"}},
    ]}]}),
    "messages[0].content[0]"
)]
#[case::file(
    estimate_responses,
    json!({"model": "gpt-4o", "input": [{"role": "user", "content": [
        {"type": "input_file", "file_id": "f"},
    ]}]}),
    "input[0].content[0]"
)]
#[case::stored(
    estimate_responses,
    json!({"model": "gpt-4o", "input": "Hi", "previous_response_id": "resp_1"}),
    "previous_response_id"
)]
#[case::openai_mcp(
    estimate_responses,
    json!({"model": "gpt-4o", "input": "Hi", "tools": [
        {"type": "function", "name": "get"},
        {"type": "mcp", "server_label": "s", "server_url": "https://example.com/mcp"},
    ]}),
    "tools[1]"
)]
#[case::anthropic_mcp(
    estimate_messages,
    json!({"model": CLAUDE, "messages": [], "tools": [
        {"type": "mcp_toolset", "mcp_server_name": "s"},
    ]}),
    "tools[0]"
)]
fn uncountable_content_names_its_place(
    #[case] estimate: Estimate,
    #[case] body: Value,
    #[case] expected: &str,
) {
    let Error::Unsupported { path, .. } = estimate(&body.to_string()).unwrap_err() else {
        panic!("expected an unsupported content error");
    };
    assert_eq!(path, expected);
}

#[rstest]
#[case::not_json(estimate_messages, "{")]
#[case::wrong_api(estimate_messages, r#"{"model": "gpt-4o", "input": "Hi"}"#)]
fn malformed_bodies_are_json_errors(#[case] estimate: Estimate, #[case] body: &str) {
    assert!(matches!(estimate(body), Err(Error::Json(_))));
}

#[rstest]
fn unknown_models_are_runtime_errors() {
    let body = r#"{"model": "no-such-model", "messages": []}"#;
    assert!(matches!(estimate_messages(body), Err(Error::Runtime(_))));
}
