mod common;

use std::{fs, ptr, sync::Arc, time::Duration};

use axum::http::StatusCode;
use common::{request, vocabulary, WORDS};
use rstest::rstest;
use serde_json::json;
use sha2::{Digest, Sha256};
use stopdividingbyfour_registry::{LabelSource, ModelCatalog};
use stopdividingbyfour_server::{router, App, HfCache};
use stopdividingbyfour_tokenizers::count_raw;
use tempfile::TempDir;

#[test]
fn dockerfile_caches_pinned_tokenizers_by_digest() {
    let catalog = ModelCatalog::read(ModelCatalog::bundled_dir()).unwrap();
    let mut checked = 0;
    for line in include_str!("../Dockerfile").lines() {
        let Some(add) = line.trim().strip_prefix("ADD --checksum=sha256:") else {
            continue;
        };
        let mut fields = add.split_whitespace();
        let checksum = fields.next().unwrap();
        let destination = fields.next_back().unwrap();
        assert_eq!(destination, format!("/tokenizers/{checksum}"));
        let (repository, _) = fields
            .next_back()
            .unwrap()
            .strip_prefix("https://huggingface.co/")
            .and_then(|path| path.split_once("/resolve/"))
            .expect("expected a Hugging Face tokenizer URL");
        assert!(
            catalog.tokenizer_files().any(|(digest, _, pins)| {
                digest == checksum
                    && pins.iter().any(|pin| {
                        matches!(pin, LabelSource::HuggingFace { repo, .. } if repo == repository)
                    })
            }),
            "no catalog pin for {repository} with digest {checksum}"
        );
        checked += 1;
    }
    assert!(
        checked > 0,
        "expected pinned tokenizers in the server image"
    );
}

#[rstest]
#[tokio::test]
async fn model_and_tokenizer_share_the_same_pinned_vocabulary(vocabulary: (TempDir, String)) {
    let (dir, digest) = vocabulary;
    let variant = std::str::from_utf8(WORDS)
        .unwrap()
        .replace("WhitespaceSplit", "Whitespace");
    let variant_digest = format!("{:x}", Sha256::digest(variant.as_bytes()));
    fs::write(dir.path().join(&variant_digest), variant).unwrap();
    let family = dir.path().join("wordlevel");
    fs::create_dir(&family).unwrap();
    fs::write(
        family.join("words.toml"),
        format!(
            r#"
        evidence = "measured"
        label_source = "org/example"
        text_counts_sha256 = "{digest}"
        [[source]]
        kind = 'huggingface'
        file = "tokenizer.json"
        sha256 = "{digest}"
        [source.checkpoints]
        "org/example" = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"
        [[source]]
        kind = 'huggingface'
        file = "tokenizer.json"
        sha256 = "{variant_digest}"
        [source.checkpoints]
        "org/variant" = "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb"
        "org/mirror" = "cccccccccccccccccccccccccccccccccccccccc"
    "#
        ),
    )
    .unwrap();
    let catalog = ModelCatalog::read(dir.path()).unwrap();
    let mirrors = catalog.checkpoints("org/variant");
    assert_eq!(mirrors.len(), 2);
    assert_eq!(mirrors, catalog.checkpoints("org/mirror"));
    assert!(mirrors.iter().all(
        |pin| matches!(pin, LabelSource::HuggingFace { sha256, .. } if *sha256 == variant_digest)
    ));
    let cache = HfCache::new(dir.path().into(), 1024, Duration::from_secs(60), 2);
    let app = router(Arc::new(
        App::new(
            catalog,
            cache,
            32,
            2 * 1024 * 1024,
            Duration::from_secs(30),
            None,
            None,
        )
        .unwrap(),
    ));
    let (status, body) = request(
        &app,
        json!({"model": "org/example", "mode": "exact", "text": "hello there"}),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        body,
        json!({"tokenizer": "words", "mode": "exact", "engine": "huggingface", "count": 2, "fallback": null})
    );
    fs::remove_file(dir.path().join(digest)).unwrap();
    let (status, body) = request(
        &app,
        json!({"tokenizer": "words", "mode": "exact", "text": "hello!"}),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["count"], 1);
    let (status, body) = request(
        &app,
        json!({"model": "org/variant", "mode": "exact", "text": "hello!"}),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        body,
        json!({"tokenizer": "words", "mode": "exact", "engine": "huggingface", "count": 2, "fallback": null})
    );
}

#[rstest]
#[tokio::test]
async fn concurrent_misses_share_one_load_and_failed_loads_can_retry(
    vocabulary: (TempDir, String),
) {
    let (dir, digest) = vocabulary;
    let cache = HfCache::new(dir.path().into(), 1024, Duration::from_secs(60), 2);
    let load = || cache.get(&digest, ["invalid-url".into()]);
    fs::write(dir.path().join(&digest), b"corrupt").unwrap();
    assert!(load().await.is_err());
    fs::write(dir.path().join(&digest), WORDS).unwrap();
    let (first, second) = tokio::try_join!(load(), load()).unwrap();
    assert!(ptr::eq(first.get_model(), second.get_model()));
}

#[rstest]
#[tokio::test]
async fn idle_eviction_keeps_in_flight_handles_alive(vocabulary: (TempDir, String)) {
    let (dir, digest) = vocabulary;
    let cache = HfCache::new(dir.path().into(), 1024, Duration::from_millis(5), 2);
    let first = cache.get(&digest, ["invalid-url".into()]).await.unwrap();
    tokio::time::sleep(Duration::from_millis(20)).await;
    let second = cache.get(&digest, ["invalid-url".into()]).await.unwrap();
    assert!(!ptr::eq(first.get_model(), second.get_model()));
    assert_eq!(count_raw(&first, "hello").unwrap(), 1);
}

#[rstest]
#[tokio::test]
async fn private_registry_precedes_local_and_hub_fallback(
    #[from(common::state)] state: (Arc<App>, TempDir),
) {
    use stopdividingbyfour::ModelSpec;
    let custom = |id: &str| -> std::io::Result<Option<ModelSpec>> {
        match id {
            "private/chat" | "gpt-4o" => Ok(ModelSpec::text("cl100k_base")),
            "private/unbound" => Ok(ModelSpec::text("missing-tokenizer")),
            "private/broken" => Err(std::io::ErrorKind::TimedOut.into()),
            _ => Ok(None),
        }
    };
    let app = router(Arc::new(
        Arc::into_inner(state.0).unwrap().with_registry(custom),
    ));
    for (model, tokenizer) in [
        ("private/chat", "cl100k_base"),
        ("gpt-4o", "cl100k_base"),
        ("gpt-4.1", "o200k_base"),
    ] {
        let (status, body) = request(
            &app,
            json!({"model":model,"mode":"estimate","text":"hello"}),
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(body["tokenizer"], tokenizer);
    }
    for mode in ["auto", "estimate"] {
        let (status, body) = request(
            &app,
            json!({"model":"private/unbound","mode":mode,"text":"hello"}),
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(body["fallback"], "no_estimator");
        assert_eq!(body["estimator"], "o200k_base");
    }
    let (status, _) = request(
        &app,
        json!({"model":"private/unbound","mode":"exact","text":"hello"}),
    )
    .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    let (status, _) = request(&app, json!({"model":"private/broken","text":"hello"})).await;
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
            HfCache::new(dir.path().into(), 1024, Duration::from_secs(60), 2),
            1,
            1024,
            Duration::from_secs(30),
            None,
            None,
        )
    };
    start(&manifest).unwrap();
    let extra = manifest.replacen("models = [", "models = [\"claude-uncompiled\",", 1);
    let error = start(&extra).err().expect("uncompiled request model");
    assert!(error.to_string().contains("claude-uncompiled"), "{error}");
}
