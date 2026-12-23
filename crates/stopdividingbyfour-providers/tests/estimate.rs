use rstest::rstest;
use serde_json::{json, Value};
use stopdividingbyfour_providers::{
    estimate_chat_completions, estimate_messages, estimate_responses, Error, Estimator,
    GenerateContent,
};
use stopdividingbyfour_runtime::{ImageInput, Model};

const CLAUDE: &str = "claude-sonnet-5-5";

#[rstest]
#[case("gemini-2.5-pro", 1, 3)]
#[case("gemini-unlisted", 1, 3)]
#[case("gemini-3.5-flash-lite", 1, 3)]
#[case("gemini-3.6-flash", 1, 3)]
#[case("gemini-3.7-flash", 1, 3)]
#[case("gemini-3.8-flash", 1, 3)]
#[case("gemini-4-carbon", 34, 49)]
#[case("gemini-4-helium", 34, 49)]
#[case("gemini-4-hydrogen", 34, 49)]
#[case("gemini-4-neon", 34, 49)]
#[case("gemini-helium", 34, 49)]
fn gemini_counts_parts_and_roles(#[case] model: &str, #[case] first: usize, #[case] chat: usize) {
    let part = json!({"text": "Hello"});
    let raw = stopdividingbyfour_runtime::estimate_text(model, "Hello")
        .unwrap()
        .count;
    let contents = json!({"contents": [{"parts": [part, part]}]});
    let request: GenerateContent = serde_json::from_value(contents).unwrap();
    let estimate = request.estimate(model).unwrap();
    assert_eq!(estimate.tokens.text, 2 * raw);
    assert_eq!(estimate.tokens.overhead, first);

    let wrapped = json!({"generateContentRequest": {
        "model": format!("models/{model}"),
        "systemInstruction": {"parts": [part]},
        "contents": [
            {"role": "user", "parts": [part]},
            {"role": "model", "parts": [part]},
            {"role": "user", "parts": [part]}
        ]
    }});
    let request: GenerateContent = serde_json::from_value(wrapped).unwrap();
    let estimate = request.estimate(model).unwrap();
    assert_eq!(estimate.tokens.text, 4 * raw);
    assert_eq!(estimate.tokens.overhead, chat);
    assert!(!estimate.calibrated);
}

#[rstest]
#[case(json!({"generation_config": null}))]
#[case(json!({"generationConfig": null}))]
#[case(json!({"generationConfig": {"responseMimeType": null}}))]
fn null_gemini_settings_count_like_omitted_settings(#[case] mut body: Value) {
    body["contents"] = json!([{"parts":[{"text":"Hello"}]}]);
    let request: GenerateContent =
        serde_json::from_value(json!({"generateContentRequest":body})).unwrap();
    assert_eq!(request.estimate("gemini-4-carbon").unwrap().total(), 35);
}

#[rstest]
#[case(json!({"contents": []}))]
#[case(json!({"contents": [{"parts": []}]}))]
#[case(json!({"contents": [{"parts": [["hello"]]}]}))]
#[case(json!({"contents": [{"role": "assistant", "parts": [{"text":"hello"}]}]}))]
#[case(json!({"contents": [{"role": {"user":null}, "parts": [{"text":"Hello"}]}]}))]
#[case(json!({"contents": [{"role": 0, "parts": [{"text":"Hello"}]}]}))]
#[case(json!({"contents": [{"parts": [{"text":"Hello", "inline_data":{}}]}]}))]
#[case(json!({"contents": [{"parts": [{"text":"Hello", "unknown":null}]}]}))]
#[case(json!({"contents": [{"parts": [{"text":"Hello"}]}], "generateContentRequest":{}}))]
#[case(json!({"contents": [{"parts": [{"text":"Hello"}]}], "generateContentRequest":{"contents":[{"parts":[{"text":"Hi"}]}]}}))]
#[case(json!({"contents": [{"parts": [{"inlineData": {"data":"AA=="}}]}]}))]
#[case(json!({"contents": [{"parts": [{"text":"hello"}]}], "tools": [{}]}))]
#[case(json!({"generateContentRequest": {"model":"models/gemini-3.8-flash","contents":[{"parts":[{"text":"x"}]}]}}))]
fn gemini_rejects_uncountable_requests(#[case] body: Value) {
    if let Ok(request) = serde_json::from_value::<GenerateContent>(body) {
        assert!(request.estimate("gemini-4-carbon").is_err());
    }
}

/// The first bytes of a 1x1 PNG, through its dimensions.
const PNG: &str = "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJ";

fn png_tokens(model: &str) -> usize {
    Model::from_id(model)
        .unwrap()
        .count_image(ImageInput::new(1, 1).unwrap())
        .unwrap()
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
#[case("mistral-medium-3-5", 15)]
#[case("mistral-small-2603", 15)]
#[case("mistral-large-4", 15)]
#[case("mistral-5-flash", 15)]
#[case("mistral-5-nano", 15)]
#[case("codestral-2508", 3)]
fn mistral_counts_roles_as_controls(#[case] model: &str, #[case] first: usize) {
    let estimator = Estimator::default();
    let raw = stopdividingbyfour_runtime::estimate_text(model, "x").unwrap();
    assert_eq!(raw.count, 1);
    let user = json!({"role":"user","content":"x"});
    let assistant = json!({"role":"assistant","content":"x"});
    let system = json!({"role":"system","content":"x"});
    for (input, texts, overhead) in [
        (json!("x"), 1, first),
        (json!([user, user]), 2, first + 1),
        (json!([system, user]), 2, first + 2),
        (json!([user, assistant, user]), 3, first + 3),
    ] {
        let body = json!({"model": model, "input": input});
        let result = estimate_responses(&body.to_string()).unwrap();
        assert_eq!(
            estimator.estimate_responses(&body.to_string()).unwrap(),
            result
        );
        assert_eq!(result.tokens.text, texts);
        assert_eq!(result.tokens.overhead, overhead);
        assert!(!result.calibrated);
        if input.is_array() {
            let chat = json!({"model":model, "messages":input});
            assert_eq!(
                estimate_chat_completions(&chat.to_string()).unwrap(),
                result
            );
            assert_eq!(
                estimator
                    .estimate_chat_completions(&chat.to_string())
                    .unwrap(),
                result
            );
        }
    }
    let body = json!({"model":model, "instructions":"x", "input":"x"});
    assert_eq!(
        estimate_responses(&body.to_string()).unwrap().total(),
        first + 4
    );
}

#[test]
fn mistral_renders_both_function_shapes_as_one_tool_array() {
    let model = "mistral-large-4";
    let function = json!({"name":"f", "parameters":{"type":"object","properties":{}}});
    let chat = json!({"model":model, "messages":[{"role":"user","content":"x"}],
        "tools":[{"type":"function","function":function}]});
    let mut tool = function;
    tool["type"] = json!("function");
    let count = |tools: Value| {
        let body = json!({"model":model,"input":"x","tools":tools});
        estimate_responses(&body.to_string()).unwrap()
    };
    let one = count(json!([tool]));
    assert_eq!(estimate_chat_completions(&chat.to_string()).unwrap(), one);
    assert_eq!(one.tokens.overhead, 17);
    let two = count(json!([tool, tool]));
    assert_eq!(two.tokens.overhead, one.tokens.overhead);
    assert!(two.tokens.text > one.tokens.text);
    tool["parameters"]["properties"]["city"] = json!({"type":"string"});
    assert!(count(json!([tool])).tokens.text > one.tokens.text);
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
fn bodies_that_are_not_json_are_malformed() {
    assert!(matches!(estimate_messages("{"), Err(Error::Json(_))));
}
