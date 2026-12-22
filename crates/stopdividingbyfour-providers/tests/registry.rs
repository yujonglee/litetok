//! `tests/registry.json`: a registry file, also read by the Python and Node.js tests.

use stopdividingbyfour_providers::{
    Estimator, FieldCase, Registry, OFFLINE_VARIABLE, URL_VARIABLE,
};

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
    let hi = |estimator: &Estimator, id: &str| {
        let body =
            serde_json::json!({"model": id, "messages": [{"role": "user", "content": "Hi"}]});
        estimator
            .estimate_messages(&body.to_string())
            .unwrap()
            .total()
    };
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

#[test]
fn a_request_uses_the_given_url_version_and_client() {
    let request = Registry::request().url("http://localhost/v1/");
    assert_eq!(request.target().unwrap(), "http://localhost/v1/latest.json");
    let pinned = request.clone().version(7);
    let registry = pinned
        .fetch_with(&|url: &str| {
            assert_eq!(url, "http://localhost/v1/7.json");
            Ok::<_, std::io::Error>(FILE.to_string())
        })
        .unwrap();
    assert_eq!(registry.json(), FILE);

    let error = request.version(6).read(FILE).unwrap_err().to_string();
    assert_eq!(error, "invalid registry: expected version 6, not 7");
    let error = pinned.fetch_with(&|_: &str| Err::<String, _>("no route"));
    assert_eq!(
        error.unwrap_err().to_string(),
        "cannot fetch the registry: no route"
    );
}

/// Variables are per process, so each case runs this test binary again.
#[test]
fn variables_change_the_url_and_stop_downloads() {
    const CASE: &str = "REGISTRY_TEST_CASE";
    match std::env::var(CASE).as_deref() {
        Ok("url") => {
            assert_eq!(
                Registry::request().target().unwrap(),
                "http://mirror/latest.json"
            );
            let request = Registry::request().url("http://code");
            assert_eq!(request.target().unwrap(), "http://code/latest.json");
            let get = |url: &str| {
                assert_eq!(url, "http://code/latest.json");
                Ok::<_, String>(FILE.to_string())
            };
            assert_eq!(request.fetch_with(&get).unwrap().version(), 7);
        }
        Ok("offline") => {
            assert!(Registry::request().target().is_err());
            let error = Registry::request()
                .url("http://code")
                .fetch_with(&|_: &str| -> Result<String, String> { panic!("fetched") })
                .unwrap_err()
                .to_string();
            assert!(
                error.ends_with("STOPDIVIDINGBYFOUR_OFFLINE is set"),
                "{error}"
            );
        }
        _ => {
            for (case, offline) in [
                ("url", None),
                ("url", Some("")),
                ("url", Some("0")),
                ("offline", Some("1")),
                ("offline", Some("false")),
            ] {
                let mut command = std::process::Command::new(std::env::current_exe().unwrap());
                command.env_remove(OFFLINE_VARIABLE);
                if let Some(value) = offline {
                    command.env(OFFLINE_VARIABLE, value);
                }
                let status = command
                    .args(["--exact", "variables_change_the_url_and_stop_downloads"])
                    .env(CASE, case)
                    .env(URL_VARIABLE, "http://mirror")
                    .status()
                    .unwrap();
                assert!(status.success(), "{case}: {offline:?}");
            }
        }
    }
}
