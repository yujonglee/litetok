//! `tests/requests.json`: request bodies and what every implementation makes of them. The Python
//! and Node.js tests run the same file, because `bindings/node/requests.js` reads bodies by itself.
//!
//! Each case has an `estimate`, the exact `error`, or `malformed: true` where only the kind of
//! error is shared. Retraining an estimator may change the `text` and `overhead` of its cases.

use serde::Deserialize;
use serde_json::{json, value::RawValue, Map, Value};
use stopdividingbyfour_providers::{
    estimate_chat_completions, estimate_messages, estimate_responses, Error,
};

#[derive(Deserialize)]
struct Case {
    api: String,
    name: String,
    /// Raw, because some bodies nest deeper than serde_json reads.
    body: Box<RawValue>,
    #[serde(flatten)]
    expected: Map<String, Value>,
}

fn outcome(api: &str, body: &str) -> (&'static str, Value) {
    let result = match api {
        "messages" => estimate_messages(body),
        "chat_completions" => estimate_chat_completions(body),
        "responses" => estimate_responses(body),
        _ => panic!("unknown API {api}"),
    };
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

#[test]
fn shared_request_cases() {
    let cases: Vec<Case> = serde_json::from_str(include_str!("requests.json")).unwrap();
    assert!(!cases.is_empty());
    let mut failures = Vec::new();
    for Case {
        api,
        name,
        body,
        expected,
    } in &cases
    {
        let (kind, actual) = outcome(api, body.get());
        if expected.get(kind) != Some(&actual) {
            failures.push(format!("{api}, {name}: got {kind} {actual}"));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}
