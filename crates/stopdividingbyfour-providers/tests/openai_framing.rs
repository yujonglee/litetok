use serde_json::{json, Value};
use stopdividingbyfour_providers::{
    ChatMessage, CountInput, Estimator, ProviderRequest, Registry, Responses,
};
use stopdividingbyfour_runtime::{BundledCatalog, Model, ModelRegistry, ModelSpec, Request};

const MODEL: &str = "gpt-6.3-astra";
const PUBLISHED: &str = include_str!("../../../apps/registry/public/v1/latest.json");

fn downloaded(source: &str) -> Estimator {
    Estimator::builder()
        .registry(Registry::from_json(source).unwrap())
        .build()
        .unwrap()
}

fn hello() -> CountInput {
    CountInput::Messages(vec![ChatMessage {
        role: "user".into(),
        name: None,
        content: "Hello".into(),
    }])
}

#[test]
fn single_user_counts_the_measured_wrapper_once() {
    for estimator in [Estimator::default(), downloaded(PUBLISHED)] {
        let raw = estimator.count_estimate(MODEL, "Hello").unwrap();
        assert_eq!(raw, 1);
        let messages = json!([{"role": "user", "content": "Hello"}]);
        let responses = |input| {
            let body = json!({"model": MODEL, "input": input});
            estimator.estimate_responses(&body.to_string()).unwrap()
        };
        let estimate = responses(messages.clone());
        assert_eq!(estimate.total(), raw + 6);
        assert_eq!(estimate.tokens.text, raw);
        assert_eq!(estimate.tokens.overhead, 6);
        assert!(!estimate.calibrated);
        assert_eq!(responses(json!("Hello")), estimate);
        assert_eq!(
            responses(
                json!([{"role": "user", "content": [{"type": "input_text", "text": "Hello"}]}])
            ),
            estimate
        );
        let chat = json!({"model": MODEL, "messages": messages});
        assert_eq!(
            estimator
                .estimate_chat_completions(&chat.to_string())
                .unwrap(),
            estimate
        );
        let model = estimator.model(MODEL).unwrap();
        assert_eq!(model.estimate_request(hello()).unwrap(), estimate);
    }
}

#[test]
fn raw_aliases_follow_the_selected_spec() {
    let spec = BundledCatalog.lookup(MODEL).unwrap().unwrap();
    let alias = Model::from_spec("private/chat", &spec).unwrap();
    assert_eq!(alias.estimate_request(hello()).unwrap().total(), 7);

    let plain = ModelSpec::text("o200k_base").unwrap();
    let remapped = Model::from_spec(MODEL, &plain).unwrap();
    assert_eq!(remapped.estimate_request(hello()).unwrap().total(), 8);
}

#[test]
fn downloaded_models_can_replace_or_remove_the_bundled_measurement() {
    let mut file: Value = serde_json::from_str(PUBLISHED).unwrap();
    let models = file["models"].as_array_mut().unwrap();
    let rule = models.iter_mut().find(|m| m["id"] == MODEL).unwrap();
    let mut alias = rule.clone();
    alias["id"] = json!("private/chat");
    alias["provider"]["single_message_overhead"] = json!(11);
    rule["provider"] = Value::Null;
    models.push(alias);
    let estimator = downloaded(&file.to_string());
    for (id, expected) in [(MODEL, 8), ("private/chat", 12)] {
        let body = json!({"model": id, "input": "Hello"});
        let estimate = estimator.estimate_responses(&body.to_string()).unwrap();
        assert_eq!(estimate.total(), expected);
    }
}

#[test]
fn other_shapes_keep_the_generic_role_and_framing_costs() {
    let estimator = Estimator::default();
    // Same tokenizer, without a measured wrapper.
    let generic = "gpt-4o";
    let user = json!({"role": "user", "content": "Hello"});
    for body in [
        json!({"messages": [user, user]}),
        json!({"messages": [{"role": "user", "name": "Ada", "content": "Hello"}]}),
        json!({"messages": [{"role": "assistant", "content": "Hello"}]}),
        json!({"messages": [user], "tools": [{"type": "function", "name": "f"}]}),
        json!({"messages": [user], "response_format": {"type": "json_object"}}),
        json!({"messages": [user, user], "reasoning_effort": "high"}),
        json!({"messages": [user], "reasoning_effort": "high", "tools": [{"type": "function", "name": "f"}]}),
        json!({"messages": [{"role": "user", "content": [
            {"type": "text", "text": "Hello"}, {"type": "text", "text": "world"}
        ]}]}),
    ] {
        let count = |model: &str| {
            let mut chat = body.clone();
            chat["model"] = json!(model);
            estimator
                .estimate_chat_completions(&chat.to_string())
                .unwrap()
        };
        assert_eq!(count(MODEL), count(generic), "{body}");
    }
    let anthropic = json!({"model": MODEL, "messages": [user]});
    let estimate = estimator.estimate_messages(&anthropic.to_string()).unwrap();
    assert_eq!((estimate.tokens.text, estimate.tokens.overhead), (2, 3));
}

#[test]
fn reasoning_does_not_add_prompt_content() {
    let estimator = Estimator::default();
    for (mut body, expected) in [
        (json!({"text": {"format": {"type": "text"}}}), 7),
        (json!({"text": {"format": {"type": "json_object"}}}), 8),
        (json!({"reasoning": {}}), 7),
        (json!({"reasoning": {"effort": "high"}}), 7),
        (json!({"reasoning": {"summary": "detailed"}}), 7),
        (
            json!({"reasoning": {"effort": "high"}, "text": {"format": {"type": "json_object"}}}),
            8,
        ),
    ] {
        body["model"] = json!(MODEL);
        body["input"] = json!("Hello");
        let estimate = estimator.estimate_responses(&body.to_string()).unwrap();
        assert_eq!(estimate.total(), expected, "{body}");
    }

    let chat = json!({
        "model": MODEL, "messages": [{"role": "user", "content": "Hello"}],
        "reasoning_effort": "high"
    });
    let estimate = estimator
        .estimate_chat_completions(&chat.to_string())
        .unwrap();
    assert_eq!(estimate.total(), 7);
}

#[test]
fn reasoning_still_disables_joint_calibration() {
    let body: Responses = serde_json::from_value(json!({
        "model": "claude-sonnet-5-5", "input": "Hello", "reasoning": {"effort": "high"}
    }))
    .unwrap();
    let request = ProviderRequest::try_from(body).unwrap();
    assert!(!request.calibration_eligible());
    assert!(!request.estimate().unwrap().calibrated);
}
