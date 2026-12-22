//! `tests/registry.json`: a registry file, also read by the Python and Node.js tests.

use stopdividingbyfour_providers::{Estimator, FieldCase, Registry};

const FILE: &str = include_str!("registry.json");
const BASE: &str = "claude-sonnet-5-5";

fn estimator(models: &str) -> Estimator {
    let registry = Registry::from_json(FILE).unwrap();
    Estimator::from_json(models, FieldCase::Snake, Some(registry)).unwrap()
}

#[test]
fn models_this_release_cannot_estimate_are_left_out() {
    let registry = Registry::from_json(FILE).unwrap();
    assert_eq!(registry.version(), 7);
    let ids: Vec<_> = registry.models().iter().map(|model| model.id()).collect();
    assert_eq!(ids, ["claude-mythos-5", "claude-next"]);
}

#[test]
fn custom_models_override_the_registry_and_it_overrides_built_in_models() {
    let hi = |estimator: &Estimator, id| estimator.estimate_single_user(id, "Hi").unwrap();
    let expected = hi(&Estimator::default(), BASE);

    let fetched = estimator("[]");
    assert_eq!(fetched.registry_version(), Some(7));
    assert_eq!(hi(&fetched, "claude-mythos-5"), expected + 100);
    assert_eq!(hi(&fetched, "claude-next"), expected + 200);
    let body = r#"{"model": "claude-sonnet-5-5", "messages": [{"role": "user", "content": "Hi"}]}"#;
    assert!(fetched.estimate_messages(body).unwrap().calibrated);

    let custom = estimator(
        r#"[{"id": "claude-mythos-5", "base": "claude-sonnet-5-5", "framing": {"reply": 7}},
            {"id": "mine", "base": "claude-next", "framing": {"per_message": 3}}]"#,
    );
    assert_eq!(hi(&custom, "claude-mythos-5"), expected + 1);
    assert_eq!(hi(&custom, "mine"), expected + 201);
}

#[test]
fn a_file_of_another_shape_is_an_error() {
    for json in [
        "<html>",
        "[]",
        "{}",
        r#"{"version": 0, "models": []}"#,
        r#"{"version": 1}"#,
    ] {
        let error = Registry::from_json(json).unwrap_err().to_string();
        assert!(error.starts_with("invalid registry: "), "{error}");
    }
}

/// What `apps/registry` serves now has to be readable by this release.
#[test]
fn the_published_registry_matches_the_built_in_models() {
    let json = include_str!("../../../apps/registry/public/v1/latest.json");
    let registry = Registry::from_json(json).unwrap();
    for model in stopdividingbyfour_runtime::request_models() {
        let id = model.id.as_str();
        let expected = *model.framing;
        match registry.models().iter().find(|model| model.id() == id) {
            Some(published) => assert_eq!(published.framing, expected, "{id}"),
            None => assert_eq!(id, BASE),
        }
    }
}
