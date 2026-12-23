//! Rust-specific custom model checks. The shared cases run in `requests.rs`.

use rstest::rstest;
use serde_json::json;
use stopdividingbyfour_providers::{Estimator, FieldCase};
use stopdividingbyfour_runtime::{request_model, request_models, CustomModel, CustomModelError};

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
            for name in ["copy", id] {
                let body = json!({"model": name, "messages": [{"role": "user", "content": text}]});
                let estimate = estimator.estimate_messages(&body.to_string()).unwrap();
                assert_eq!(estimate.total(), expected);
                assert_eq!(estimate.calibrated, name == id && model.is_measured());
            }
        }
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
