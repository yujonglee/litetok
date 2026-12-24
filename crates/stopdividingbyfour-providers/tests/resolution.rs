use serde_json::{json, Value};
use stopdividingbyfour_providers::{
    ChatCompletions, Estimator, FieldCase, ProviderRequest, Registry, RequestBody, Responses,
};
use stopdividingbyfour_runtime::{Model, RequestFrame};

const MODEL: &str = "mistral-large-4";

fn check_resolution(body: impl RequestBody + Clone, model: &Model) {
    let explicit = body.clone().into_request(model.request_frame()).unwrap();
    let expected = explicit.estimate_with(|_| Ok(model.clone())).unwrap();
    let bundled = body
        .clone()
        .into_request(RequestFrame::for_model(body.model()))
        .unwrap();
    let request: ProviderRequest = body.try_into().unwrap();
    assert_eq!(request.estimate().unwrap(), bundled.estimate().unwrap());
    let callback = request.estimate_with(|_| Ok(model.clone())).unwrap();
    let direct = model.estimate_request(&request).unwrap();
    assert_eq!(callback, expected);
    assert_eq!(direct, expected);
}

#[test]
fn preconverted_requests_follow_the_resolved_model() {
    let mut file: Value = serde_json::from_str(include_str!("registry.json")).unwrap();
    file["models"].as_array_mut().unwrap().push(json!({
        "id": MODEL, "tokenizer": "o200k_base", "reason": "explicit", "exact": "unsupported"
    }));
    let registry = Registry::from_json(&file.to_string()).unwrap();
    let estimator = Estimator::from_json("[]", FieldCase::Snake, Some(registry)).unwrap();
    let model = estimator.model(MODEL).unwrap();
    let function = json!({"name":"a","parameters":{"type":"object"}});
    let mut responses = json!({"model":MODEL,"input":"x"});
    check_resolution(
        serde_json::from_value::<Responses>(responses.clone()).unwrap(),
        &model,
    );
    responses["tools"] = json!([{"type":"function","name":"a","parameters":{"type":"object"}}]);
    let chat = json!({"model":MODEL,"messages":[{"role":"user","content":"x"}],
        "tools":[{"type":"function","function":function}]});
    let joint = Model::from_id("claude-sonnet-5-5").unwrap();
    let bundled = Model::from_id(MODEL).unwrap();
    for resolved in [&model, &joint] {
        check_resolution(
            serde_json::from_value::<Responses>(responses.clone()).unwrap(),
            resolved,
        );
        check_resolution(
            serde_json::from_value::<ChatCompletions>(chat.clone()).unwrap(),
            resolved,
        );
    }
    responses["model"] = json!("gpt-4o");
    check_resolution(
        serde_json::from_value::<Responses>(responses).unwrap(),
        &bundled,
    );
}

#[test]
fn chat_documents_and_settings_follow_the_resolved_frame() {
    let cohere = Model::from_id("command-a-03-2025").unwrap();
    let openai = Model::from_id("gpt-4o").unwrap();
    for (id, resolved) in [("gpt-4o", &cohere), ("command-a-03-2025", &openai)] {
        for mut chat in [
            json!({"documents":[{"data":{"text":"Several words of context."}}]}),
            json!({"documents":[{"data":{"text":"Context","title":"Title"}}]}),
            json!({"response_format":{"type":"json_object"}}),
            json!({"safety_mode":"STRICT"}),
        ] {
            chat["model"] = json!(id);
            chat["messages"] = json!([{"role":"user","content":"Hello"}]);
            check_resolution(
                serde_json::from_value::<ChatCompletions>(chat).unwrap(),
                resolved,
            );
        }
    }
}

#[test]
fn explicit_frame_overrides_the_model() {
    let body: Responses = serde_json::from_value(json!({"model":MODEL,"input":"x"})).unwrap();
    let request = body.into_request(RequestFrame::default()).unwrap();
    assert_eq!(request.estimate().unwrap().tokens.overhead, 6);
}

#[test]
fn legacy_chat_functions_use_the_same_mistral_template() {
    let function = json!({"name":"f","parameters":{"type":"object","properties":{}}});
    let mut chat = json!({"model":MODEL,"messages":[{"role":"user","content":"x"}]});
    let estimator = Estimator::default();
    let count = |body: &Value| {
        estimator
            .estimate_chat_completions(&body.to_string())
            .unwrap()
    };
    chat["functions"] = json!([function]);
    let legacy = count(&chat);
    check_resolution(
        serde_json::from_value::<ChatCompletions>(chat.clone()).unwrap(),
        &Model::from_id("gpt-4o").unwrap(),
    );
    chat.as_object_mut().unwrap().remove("functions");
    chat["tools"] = json!([{"type":"function","function":function}]);
    assert_eq!(legacy, count(&chat));
}

fn mistral_snapshot(assignment: &str) -> Estimator {
    let mut file: Value =
        serde_json::from_str(include_str!("../../../apps/registry/public/v1/latest.json")).unwrap();
    let tokenizer = file["tokenizers"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .find(|t| t["id"] == MODEL)
        .unwrap();
    tokenizer["assignment"] = json!(assignment);
    let registry = Registry::from_json(&file.to_string()).unwrap();
    Estimator::builder().registry(registry).build().unwrap()
}

#[test]
fn explicit_exclusions_prevent_text_substitution() {
    let body = json!({"model":MODEL,"input":"x"});
    assert!(matches!(
        mistral_snapshot("disabled").estimate_responses(&body.to_string()),
        Err(stopdividingbyfour_providers::Error::Runtime(
            stopdividingbyfour_runtime::Error::EstimationDisabled { .. }
        ))
    ));
}

#[test]
fn substitute_text_weights_keep_the_snapshots_image_counter() {
    let estimator = mistral_snapshot("unsupported");
    let mut content = vec![json!({"type":"input_image",
        "image_url":"data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJ"})];
    for expected in [16, 17] {
        let body = json!({"model":MODEL,"input":[{"role":"user","content":content}]});
        let estimate = estimator.estimate_responses(&body.to_string()).unwrap();
        let request =
            ProviderRequest::try_from(serde_json::from_value::<Responses>(body).unwrap()).unwrap();
        assert_eq!(
            request.estimate_with(|id| estimator.model(id)).unwrap(),
            estimate
        );
        assert_eq!(estimate.tokens.image, 1);
        assert_eq!(estimate.total(), expected);
        content.push(json!({"type":"input_text","text":"x"}));
    }
}
