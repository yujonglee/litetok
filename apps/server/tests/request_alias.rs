mod common;

use std::{fs, sync::Arc};

use axum::http::StatusCode;
use serde_json::json;
use stopdividingbyfour::{Framing, Message, Messages, Model, ModelSpec};
use stopdividingbyfour_registry::ModelCatalog;
use stopdividingbyfour_server::router;
use stopdividingbyfour_tokenizers::resolver::Local;

const BASE: &str = "claude-sonnet-5-5";

fn modified_catalog() -> ModelCatalog {
    let dir = tempfile::tempdir().unwrap();
    let family = "unknown/claude-4.7-5.x.toml";
    let manifest = fs::read_to_string(ModelCatalog::bundled_dir().join(family))
        .unwrap()
        .replacen("reply = 6", "reply = 16", 1);
    fs::create_dir(dir.path().join("unknown")).unwrap();
    fs::write(dir.path().join(family), manifest).unwrap();
    ModelCatalog::read(dir.path()).unwrap()
}

#[tokio::test]
async fn private_request_alias_inherits_catalog_framing_unless_overridden() {
    let dir = tempfile::tempdir().unwrap();
    let registry = |id: &str| -> Result<Option<ModelSpec>, ()> {
        Ok(match id {
            "private/chat" => ModelSpec::request(BASE),
            "private/unframed" => ModelSpec::request(BASE)
                .unwrap()
                .with_framing(Framing::NONE),
            _ => None,
        })
    };
    let app = common::app(modified_catalog(), &dir).with_registry(registry);
    let app = router(Arc::new(app));
    for (model, expected) in [(BASE, 22), ("private/chat", 22), ("private/unframed", 4)] {
        let body =
            json!({"model": model, "messages": [{"role": "user", "content": "Hello world"}]});
        let (status, response) = common::request(&app, body).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(response["count"], expected, "{model}");
    }
}

#[test]
fn inherited_target_keeps_training_and_capabilities_separate() {
    let catalog = modified_catalog();
    let local = Local(&catalog);
    let spec = ModelSpec::request(BASE).unwrap();
    let alias = local.bind(spec.clone()).unwrap();
    assert!(alias.api.is_none());
    assert!(alias.exact_sources().is_empty());
    assert!(alias.spec.image().is_none());
    let disabled = local.bind(spec.with_assignment(None)).unwrap();
    assert!(disabled.estimator.is_none());
    assert!(Model::from_spec("private/disabled", &disabled.spec).is_err());

    let model = Model::from_spec("private/chat", &alias.spec).unwrap();
    assert_eq!(model.single_user().unwrap().trained.0.reply, 6);
    let estimate = model
        .estimate_request(Messages {
            messages: &[Message {
                role: "user",
                name: None,
                content: "Hello world",
            }],
            framing: Framing::NONE,
        })
        .unwrap();
    assert_eq!(estimate.tokens.overhead, 18);
    assert!(!estimate.calibrated);
}

#[tokio::test]
async fn explicit_exclusions_stop_local_substitution() {
    let dir = tempfile::tempdir().unwrap();
    let registry = |_: &str| -> Result<Option<ModelSpec>, ()> {
        Ok(Some(
            ModelSpec::request(BASE).unwrap().with_assignment(None),
        ))
    };
    let app = common::app(modified_catalog(), &dir).with_registry(registry);
    let app = router(Arc::new(app));
    for (path, body) in [
        ("/count", json!({"model": BASE, "text":"Hello"})),
        (
            "/v1/responses/input_tokens",
            json!({"model": BASE, "input":"Hello"}),
        ),
    ] {
        let (status, _, _) = common::post_json(&app, path, body, &[]).await;
        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    }
}
