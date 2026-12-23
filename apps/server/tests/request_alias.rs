mod common;

use std::{fs, sync::Arc, time::Duration};

use axum::http::StatusCode;
use serde_json::json;
use stopdividingbyfour::{Framing, Message, Messages, Model, ModelSpec};
use stopdividingbyfour_registry::ModelCatalog;
use stopdividingbyfour_server::{router, App, Upstreams};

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
    let registry = |id: &str| -> Result<Option<ModelSpec>, ()> {
        Ok(match id {
            "private/chat" => ModelSpec::request(BASE),
            "private/unframed" => ModelSpec::request(BASE)
                .unwrap()
                .with_framing(Framing::NONE),
            _ => None,
        })
    };
    let app = common::app(modified_catalog()).with_registry(registry);
    let app = router(Arc::new(app));
    for (model, expected) in [(BASE, 22), ("private/chat", 22), ("private/unframed", 4)] {
        let body =
            json!({"model": model, "messages": [{"role": "user", "content": "Hello world"}]});
        let (status, _, response) =
            common::post_json(&app, "/v1/messages/count_tokens", body, &[]).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(response["input_tokens"], expected, "{model}");
    }
}

#[test]
fn inherited_target_keeps_training_and_capabilities_separate() {
    let catalog = modified_catalog();
    let spec = catalog
        .resolve_text(stopdividingbyfour_registry::ModelId::new(BASE).unwrap())
        .unwrap()
        .spec(BASE);
    let model = Model::from_spec("private/chat", &spec).unwrap();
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
    let registry = |_: &str| -> Result<Option<ModelSpec>, ()> {
        Ok(Some(
            ModelSpec::request(BASE).unwrap().with_assignment(None),
        ))
    };
    let app = common::app(modified_catalog()).with_registry(registry);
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

#[tokio::test]
async fn private_registry_precedes_local_mappings_and_can_fail() {
    let custom = |id: &str| -> std::io::Result<Option<ModelSpec>> {
        match id {
            "private/chat" | "gpt-4o" => Ok(ModelSpec::text("cl100k_base")),
            "private/unbound" => Ok(ModelSpec::text("missing-tokenizer")),
            "private/broken" => Err(std::io::ErrorKind::TimedOut.into()),
            _ => Ok(None),
        }
    };
    let catalog = ModelCatalog::read(ModelCatalog::bundled_dir()).unwrap();
    let app = router(Arc::new(common::app(catalog).with_registry(custom)));
    for (model, tokenizer) in [
        ("private/chat", "cl100k_base"),
        ("gpt-4o", "cl100k_base"),
        ("gpt-4.1", "o200k_base"),
        ("private/unbound", "o200k_base"),
    ] {
        let (status, headers, _) =
            common::post_json(&app, "/count", json!({"model":model,"text":"hello"}), &[]).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(headers["x-tokenizer"], tokenizer);
    }
    let (status, _) = common::request(&app, json!({"model":"private/broken","text":"hello"})).await;
    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE);
}

#[test]
fn startup_accepts_custom_framing_but_rejects_uncompiled_request_models() {
    let dir = tempfile::tempdir().unwrap();
    let family = "unknown/claude-4.7-5.x.toml";
    let manifest = fs::read_to_string(ModelCatalog::bundled_dir().join(family))
        .unwrap()
        .replace("per_message = 2", "per_message = 3");
    fs::create_dir(dir.path().join("unknown")).unwrap();
    let start = |contents: &str| {
        fs::write(dir.path().join(family), contents).unwrap();
        App::new(
            ModelCatalog::read(dir.path()).unwrap(),
            1,
            1024,
            Duration::from_secs(30),
            Upstreams::default(),
        )
    };
    start(&manifest).unwrap();
    let extra = manifest.replacen("models = [", "models = [\"claude-uncompiled\",", 1);
    let error = start(&extra).err().expect("uncompiled request model");
    assert!(error.to_string().contains("claude-uncompiled"), "{error}");
}
