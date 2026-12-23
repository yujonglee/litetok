//! Python and Node.js also run `requests.json` and `custom-models.json`. Node.js reads request
//! bodies independently and spells custom model fields in camel case.
//!
//! Each case has an `estimate`, the exact `error`, or `malformed: true` where only the kind of
//! error is shared. Retraining an estimator may change the `text` and `overhead` of its cases.

use rstest::rstest;
use serde::Deserialize;
use serde_json::{json, value::RawValue, Map, Value};
use stopdividingbyfour_providers::{
    estimate_chat_completions, estimate_messages, estimate_responses, Error, Estimator, FieldCase,
    Result,
};
use stopdividingbyfour_runtime::RequestEstimate;

#[derive(Deserialize)]
struct Case {
    api: String,
    name: String,
    models: Option<Box<RawValue>>,
    /// Raw, because some bodies nest deeper than serde_json reads.
    body: Box<RawValue>,
    #[serde(flatten)]
    expected: Map<String, Value>,
}

fn estimate(case: &Case, estimator: Option<&Estimator>) -> Result<RequestEstimate> {
    let body = case.body.get();
    match (case.api.as_str(), estimator) {
        ("messages", None) => estimate_messages(body),
        ("messages", Some(estimator)) => estimator.estimate_messages(body),
        ("chat_completions", None) => estimate_chat_completions(body),
        ("chat_completions", Some(estimator)) => estimator.estimate_chat_completions(body),
        ("responses", None) => estimate_responses(body),
        ("responses", Some(estimator)) => estimator.estimate_responses(body),
        (api, _) => panic!("unknown API {api}"),
    }
}

fn outcome(result: Result<RequestEstimate>) -> (&'static str, Value) {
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
        Err(Error::Json(_)) => ("malformed", json!(true)),
        Err(error) => ("error", json!(error.to_string())),
    }
}

#[rstest]
#[case::requests(include_str!("requests.json"))]
#[case::custom_models(include_str!("custom-models.json"))]
fn shared_request_cases(#[case] json: &str) {
    let cases: Vec<Case> = serde_json::from_str(json).unwrap();
    assert!(!cases.is_empty());
    let default = Estimator::default();
    let mut failures = Vec::new();
    for case in &cases {
        let mut check = |source: &str, result| {
            let (kind, actual) = outcome(result);
            if case.expected.get(kind) != Some(&actual) {
                failures.push(format!(
                    "{source}, {}, {}: got {kind} {actual}",
                    case.api, case.name
                ));
            }
        };
        if let Some(models) = &case.models {
            let result = Estimator::from_json(models.get(), FieldCase::Snake, None)
                .and_then(|estimator| estimate(case, Some(&estimator)));
            check("custom estimator", result);
        } else {
            check("free function", estimate(case, None));
            check("default estimator", estimate(case, Some(&default)));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}
