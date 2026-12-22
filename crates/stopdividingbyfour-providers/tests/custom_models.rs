//! `tests/custom-models.json`: custom models, a request body, and what every implementation makes of
//! them. The Python and Node.js tests run the same file; Node.js spells the fields in camel case.

use rstest::rstest;
use serde::Deserialize;
use serde_json::{json, value::RawValue, Map, Value};
use stopdividingbyfour_providers::{Estimator, FieldCase};
use stopdividingbyfour_runtime::{request_model, request_models, CustomModel, CustomModelError};

#[derive(Deserialize)]
struct Case {
    name: String,
    models: Box<RawValue>,
    api: String,
    body: Box<RawValue>,
    #[serde(flatten)]
    expected: Map<String, Value>,
}

fn outcome(case: &Case) -> (&'static str, Value) {
    let result =
        Estimator::from_json(case.models.get(), FieldCase::Snake, None).and_then(|estimator| {
            let body = case.body.get();
            match case.api.as_str() {
                "messages" => estimator.estimate_messages(body),
                "chat_completions" => estimator.estimate_chat_completions(body),
                "responses" => estimator.estimate_responses(body),
                api => panic!("unknown API {api}"),
            }
        });
    match result {
        Ok(estimate) => (
            "estimate",
            json!({
                "text": estimate.tokens.text,
                "image": estimate.tokens.image,
                "audio": estimate.tokens.audio,
                "overhead": estimate.tokens.overhead,
                "calibrated": estimate.calibrated,
            }),
        ),
        Err(error) => ("error", json!(error.to_string())),
    }
}

#[test]
fn shared_custom_model_cases() {
    let cases: Vec<Case> = serde_json::from_str(include_str!("custom-models.json")).unwrap();
    assert!(!cases.is_empty());
    let mut failures = Vec::new();
    for case in &cases {
        let (kind, actual) = outcome(case);
        if case.expected.get(kind) != Some(&actual) {
            failures.push(format!("{}: got {kind} {actual}", case.name));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[rstest]
fn camel_case_names_every_field() {
    let models = r#"[{"id": "m", "base": "claude-sonnet-5-5", "framing": {
        "perMessage": 1, "perName": 1, "reply": 1, "system": 1, "tools": {
            "present": 1, "presentSerial": 1, "choiceAny": 1, "choiceTool": 1,
            "singleCall": 1, "parallelTurn": 1, "parallelCall": 1, "perInput": 1
        }
    }}]"#;
    assert!(Estimator::from_json(models, FieldCase::Camel, None).is_ok());
    let snake = r#"[{"id": "m", "base": "claude-sonnet-5-5", "framing": {"per_name": 1}}]"#;
    assert_eq!(
        Estimator::from_json(snake, FieldCase::Camel, None)
            .unwrap_err()
            .to_string(),
        "invalid custom models: models[0].framing.per_name is not a known field"
    );
}

#[rstest]
fn a_copy_of_a_built_in_model_counts_like_it() {
    for model in request_models() {
        let id = model.id.as_str();
        let copy = CustomModel::new("copy", id).unwrap();
        let estimator = Estimator::builder().model(copy).build().unwrap();
        for text in ["Hi", "Hello, Claude", "안녕 🐾", " "] {
            let expected = model.try_estimate_bytes(text.as_bytes()).unwrap();
            assert_eq!(estimator.estimate_single_user("copy", text), Ok(expected));
            assert_eq!(estimator.estimate_single_user(id, text), Ok(expected));
            let body = json!({"model": "copy", "messages": [{"role": "user", "content": text}]});
            let estimate = estimator.estimate_messages(&body.to_string()).unwrap();
            assert_eq!(estimate.total(), expected);
            assert!(!estimate.calibrated);
        }
        assert!(estimator.estimate_single_user("copy", "").is_err());
    }
}

#[rstest]
fn the_builder_checks_its_models() {
    let model = || CustomModel::new("m", "claude-sonnet-5-5").unwrap();
    assert_eq!(
        model().framing,
        request_model("claude-sonnet-5-5").unwrap().framing.0
    );

    let mut large = model();
    large.framing.tools.per_input = CustomModel::MAX_FRAMING + 1;
    let id = "m".to_string();
    assert_eq!(
        Estimator::builder().model(large).build().unwrap_err(),
        CustomModelError::FramingTooLarge { id: id.clone() }
    );
    assert_eq!(
        Estimator::builder()
            .model(model())
            .model(model())
            .build()
            .unwrap_err(),
        CustomModelError::Duplicate { id }
    );
}
