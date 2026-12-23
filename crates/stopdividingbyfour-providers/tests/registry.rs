//! `tests/registry.json`: a registry file, also read by the Python and Node.js tests.

use stopdividingbyfour_providers::{
    Estimator, FieldCase, Registry, OFFLINE_VARIABLE, URL_VARIABLE,
};

const FILE: &str = include_str!("registry.json");
const PUBLISHED: &str = include_str!("../../../apps/registry/public/v1/latest.json");
const BASE: &str = "claude-sonnet-5-5";

fn estimator(models: &str) -> Estimator {
    let registry = Registry::from_json(FILE).unwrap();
    Estimator::from_json(models, FieldCase::Snake, Some(registry)).unwrap()
}

#[test]
fn explicit_ids_include_aliases() {
    let registry = Registry::from_json(FILE).unwrap();
    assert_eq!(registry.version(), 7);
    assert!(registry.ids().any(|id| id == "claude-next"));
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

#[test]
fn a_v1_registry_keeps_bundled_video_for_models_and_custom_specs() {
    use stopdividingbyfour_runtime::{Error, Modality, Model, ModelSpec, VideoInput};

    let json = include_str!("../../../apps/registry/public/v1/latest.json");
    let registry = Registry::from_json(json).unwrap();
    let id = "gemini-3.5-flash";
    let clip = VideoInput::from_ms(1500);
    let expected = Model::from_id(id).unwrap().count_video(clip).unwrap();
    let fetched = registry.model(id).unwrap();
    assert!(fetched.supports(Modality::Video));
    let estimator = Estimator::builder().registry(registry).build().unwrap();
    let model = estimator.model(id).unwrap();
    assert_eq!(model.registry_version(), fetched.registry_version());
    assert_eq!(model.count_video(clip).unwrap(), expected);

    let spec = ModelSpec::default().with_video(fetched.video().unwrap().id());
    let custom = Model::from_spec("private/video", &spec).unwrap();
    assert_eq!(custom.count_video(clip).unwrap(), expected);
    assert!(matches!(
        estimator.model("gpt-4o").unwrap().count_video(clip),
        Err(Error::UnsupportedModality {
            modality: Modality::Video,
            ..
        })
    ));
}

#[test]
fn custom_request_models_inherit_the_registry_bases_video_rule() {
    use stopdividingbyfour_runtime::{Model, VideoInput};

    // CustomModel requires a request fit. Give the fixture's request alias a
    // video-capable ID, since the published Gemini entry has a raw-text fit.
    let id = "gemini-3.5-flash";
    let registry = Registry::from_json(&FILE.replace("claude-next", id)).unwrap();
    let estimator = Estimator::from_json(
        r#"[{"id":"private/video","base":"gemini-3.5-flash"}]"#,
        FieldCase::Snake,
        Some(registry),
    )
    .unwrap();
    let clip = VideoInput::from_secs(2);
    let custom = estimator.model("private/video").unwrap();
    assert_eq!(
        custom.count_video(clip).unwrap(),
        Model::from_id(id).unwrap().count_video(clip).unwrap()
    );
}

#[test]
fn expanded_image_formulas_require_media_v2() {
    let registry = Registry::from_json(PUBLISHED).unwrap();
    let id = "Qwen/Qwen3-VL-8B-Instruct";
    let formula = registry.model(id).unwrap().image_formula().unwrap();
    assert_eq!(
        formula,
        stopdividingbyfour_runtime::ImageCounter::from_model(id)
            .unwrap()
            .formula()
    );
    assert!(Registry::from_json(&PUBLISHED.replacen("media-v2", "media-v1", 1)).is_err());
}

#[test]
fn gemini_media_rules_follow_input_modalities() {
    use stopdividingbyfour_runtime::{AudioCounter, Error, ImageCounter, Modality, Model};

    let registry = Registry::from_json(PUBLISHED).unwrap();
    for namespace in ["", "google/", "models/", "publishers/google/models/"] {
        // Speech synthesis produces audio from text. Image generation accepts reference images.
        for (model, image) in [
            ("gemini-3-pro-image", Some("gemini-pro-image-560")),
            ("gemini-3-pro-image-preview", Some("gemini-pro-image-560")),
            ("gemini-3.1-flash-image", Some("gemini-flash-image-1120")),
            (
                "gemini-3.1-flash-lite-image:batch",
                Some("gemini-flash-image-1120"),
            ),
            ("gemini-2.5-flash-image", Some("gemini-tile-258")),
            ("gemini-2.5-flash-preview-tts", None),
            ("gemini-2.5-pro-preview-tts", None),
            ("gemini-3.1-flash-tts-preview", None),
            ("gemini-3.8-flash-tts", None),
            ("gemini-3.8-flash-lite-tts", None),
        ] {
            let id = format!("{namespace}{model}");
            let published = registry.model(&id);
            assert!(
                matches!(
                    AudioCounter::from_model(&id),
                    Err(Error::UnsupportedModality {
                        modality: Modality::Audio,
                        ..
                    })
                ),
                "{id}"
            );
            assert_eq!(
                published.as_ref().and_then(Model::audio_formula),
                None,
                "{id}"
            );
            let expected = image.map(|name| ImageCounter::from_name(name).unwrap());
            assert_eq!(ImageCounter::from_model(&id).ok(), expected, "{id}");
            assert_eq!(
                published.as_ref().and_then(Model::image_formula),
                expected.map(|counter| counter.formula()),
                "{id}"
            );
        }

        for (model, rate) in [
            ("gemini-2.5-flash", "gemini-audio-32tps"),
            ("gemini-2.5-flash-lite:batch", "gemini-audio-32tps"),
            (
                "gemini-2.5-flash-native-audio-preview-12-2025",
                "gemini-audio-32tps",
            ),
            (
                "gemini-2.5-flash-preview-native-audio-dialog",
                "gemini-audio-32tps",
            ),
            ("gemini-2.5-flash-preview-09-2025", "gemini-audio-32tps"),
            ("gemini-2.5-pro-preview-06-05", "gemini-audio-32tps"),
            ("gemini-3.1-flash-lite", "gemini-audio-25tps"),
            ("gemini-3.1-pro-preview-customtools", "gemini-audio-25tps"),
            ("gemini-3.8-flash", "gemini-audio-25tps"),
            ("gemini-3.8-live-preview", "gemini-audio-25tps"),
            ("gemini-4-carbon", "gemini-audio-25tps"),
        ] {
            let id = format!("{namespace}{model}");
            let published = registry.model(&id).unwrap();
            let audio = AudioCounter::from_model(&id).unwrap();
            assert_eq!(audio.name(), rate, "{id}");
            assert_eq!(published.audio_formula(), Some(audio.formula()), "{id}");
            let image = ImageCounter::from_model(&id).unwrap();
            assert_eq!(published.image_formula(), Some(image.formula()), "{id}");
        }
    }
}

#[test]
fn measured_models_keep_their_estimator_and_provider_metadata() {
    use stopdividingbyfour_runtime::snapshot::MatchReason;

    let registry = Registry::from_json(PUBLISHED).unwrap();
    let measured = registry.model("gpt-6.3-astra").unwrap();
    assert_eq!(
        measured.match_reason(),
        Some(MatchReason::MatchingRawCounts)
    );
    assert!(measured.raw_spec().is_some());
    assert_eq!(
        measured.provider().unwrap().single_message_overhead,
        Some(6)
    );
}

#[test]
fn the_published_registry_matches_the_built_in_models() {
    use stopdividingbyfour_registry::snapshot::Snapshot;
    use stopdividingbyfour_runtime::{
        request_models, Error, Model, ModelId, RequestModel, TargetFrame, TokenizerFamily,
    };

    fn request(model: RequestModel<'_>) -> (ModelId<'_>, TokenizerFamily, TargetFrame) {
        (model.estimator.id, model.estimator.family, *model.framing)
    }

    let registry = Registry::from_json(PUBLISHED).unwrap();
    let snapshot = Snapshot::decode(PUBLISHED).unwrap();
    let prefixes = snapshot
        .models
        .iter()
        .filter(|rule| rule.prefix)
        .map(|rule| &rule.id)
        .chain(snapshot.images.iter().flat_map(|entry| &entry.prefixes))
        .chain(snapshot.audio.iter().flat_map(|entry| &entry.prefixes));
    let probes = prefixes.map(|prefix| format!("{prefix}probe"));
    let requests = request_models().iter().map(|model| model.id.to_string());
    let ids = registry
        .ids()
        .map(str::to_owned)
        .chain(requests)
        .chain(probes);
    for id in ids {
        let published = registry
            .model(&id)
            .unwrap_or_else(|| panic!("missing {id}"));
        // v1 has no video. Text-only models without estimators may be absent offline.
        let embedded = match Model::from_id(&id) {
            Ok(model) => Some(model),
            Err(Error::UnknownModel { .. }) => None,
            Err(err) => panic!("{id}: {err}"),
        };
        let embedded = embedded.as_ref();
        assert_eq!(
            published.image_formula(),
            embedded.and_then(Model::image_formula),
            "{id}"
        );
        assert_eq!(
            published.audio_formula(),
            embedded.and_then(Model::audio_formula),
            "{id}"
        );
        assert_eq!(
            published.raw_spec().map(|spec| spec.id),
            embedded.and_then(Model::raw_spec).map(|spec| spec.id),
            "{id}"
        );
        assert_eq!(
            published.request_model().map(request),
            embedded.and_then(Model::request_model).map(request),
            "{id}"
        );
    }
}

#[test]
fn a_request_fetches_latest_with_the_given_url_and_client() {
    let request = Registry::request().url("http://localhost/v1/");
    assert_eq!(request.target().unwrap(), "http://localhost/v1/latest.json");
    let registry = request
        .fetch_with(&|url: &str| {
            assert_eq!(url, "http://localhost/v1/latest.json");
            Ok::<_, std::io::Error>(FILE.to_string())
        })
        .unwrap();
    assert_eq!(registry.json(), FILE);

    let error = request.fetch_with(&|_: &str| Err::<String, _>("no route"));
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

fn generation(file: &serde_json::Value) -> Estimator {
    let registry = Registry::from_json(&file.to_string()).unwrap();
    Estimator::builder().registry(registry).build().unwrap()
}

#[test]
fn resolved_models_select_the_tool_format_before_rendering() {
    use serde_json::json;
    let mut file: serde_json::Value = serde_json::from_str(FILE).unwrap();
    let mut alias = file["models"]
        .as_array()
        .unwrap()
        .iter()
        .find(|entry| entry["id"] == "gpt-4o")
        .unwrap()
        .clone();
    alias["id"] = json!("mistral-large-4");
    file["models"].as_array_mut().unwrap().push(alias);
    let fetched = generation(&file);
    let custom = estimator(r#"[{"id":"mistral-large-4","base":"claude-sonnet-5-5"}]"#);
    let tool = json!({"type":"function","name":"a","parameters":{"type":"object"}});
    for (estimator, base) in [(&fetched, "gpt-4o"), (&custom, BASE)] {
        let count = |model: &str| {
            let body = json!({"model":model,"input":"x","tools":[tool]});
            estimator
                .estimate_responses(&body.to_string())
                .unwrap()
                .total()
        };
        assert_eq!(count("mistral-large-4"), count(base));
    }
}

#[test]
fn published_mistral_models_keep_their_local_frame() {
    let registry = Registry::from_json(PUBLISHED).unwrap();
    let estimator = Estimator::builder().registry(registry).build().unwrap();
    for (model, expected) in [("mistral-large-4", 16), ("codestral-2508", 4)] {
        let body = serde_json::json!({"model":model,"input":"x"});
        assert_eq!(
            estimator
                .estimate_responses(&body.to_string())
                .unwrap()
                .total(),
            expected
        );
    }
}

#[test]
fn target_updates_do_not_move_training_or_change_old_handles() {
    let body =
        r#"{"model":"claude-sonnet-5-5","messages":[{"role":"user","content":"Hello world"}]}"#;
    let mut file: serde_json::Value = serde_json::from_str(FILE).unwrap();
    let original = generation(&file);
    let before = original.estimate_messages(body).unwrap();
    assert_eq!((before.total(), before.calibrated), (12, true));
    let handle = original.model(BASE).unwrap();

    file["models"][0]["framing"]["reply"] = 16.into();
    let changed = generation(&file).estimate_messages(body).unwrap();
    assert_eq!((changed.total(), changed.calibrated), (22, false));
    let messages: stopdividingbyfour_providers::Messages = serde_json::from_str(body).unwrap();
    let request = stopdividingbyfour_providers::ProviderRequest::try_from(messages).unwrap();
    assert_eq!(handle.estimate_request(&request).unwrap(), before);
    assert_eq!(original.estimate_messages(body).unwrap(), before);

    file["fits"][0]["training"]["single_user_request"]["trained"]["reply"] = 16.into();
    assert_eq!(
        generation(&file).estimate_messages(body).unwrap().total(),
        12
    );
}

#[test]
fn reassigning_a_training_id_preserves_the_fit_for_other_models() {
    let mut file: serde_json::Value = serde_json::from_str(FILE).unwrap();
    let body = r#"{"model":"claude-next","messages":[{"role":"user","content":"Hello world"}]}"#;
    let before = generation(&file).estimate_messages(body).unwrap();
    let model = &mut file["models"][0];
    model["tokenizer"] = "o200k_base".into();
    model.as_object_mut().unwrap().remove("framing");
    let updated = generation(&file);
    assert!(updated.count_estimate(BASE, "Hello world").is_ok());
    assert_eq!(updated.estimate_messages(body).unwrap(), before);
    assert_eq!(
        updated
            .model("claude-next")
            .unwrap()
            .single_user()
            .unwrap()
            .id
            .as_str(),
        BASE
    );
}

#[test]
fn a_new_verified_bias_changes_only_the_new_generation() {
    let mut file: serde_json::Value = serde_json::from_str(FILE).unwrap();
    let old = generation(&file);
    let handle = old.model("gpt-4o").unwrap();
    let before = old.count_estimate("gpt-4o", "Hello world").unwrap();
    file["version"] = 8.into();
    file["fits"][1]["bits"][0] = 1120477417.into();
    assert!(Registry::from_json(&file.to_string()).is_err());
    file["fits"][1]["coefficients_sha256"] =
        "197c90a2f743e0ed02b738788e23a739de3cbf8b1e09eb8f9192d5e22e4fdaa6".into();
    let new = generation(&file);
    assert_eq!(
        new.count_estimate("gpt-4o", "Hello world").unwrap(),
        before + 100
    );
    assert_eq!(handle.count_estimate("Hello world").unwrap().text, before);
    assert_eq!(handle.registry_version(), Some(7));
    assert_eq!(new.registry_version(), Some(8));
}

#[test]
fn malformed_or_incompatible_generations_fail_atomically() {
    use serde_json::json;
    for (path, value) in [
        ("/schema_major", json!(2)),
        ("/request_rule", json!("future")),
        ("/version", json!(0)),
        ("/fits/0/contract", json!("linear-v2")),
        ("/fits/0/bits", json!(vec![0; 22])),
        ("/fits/0/source_sha256", json!("missing")),
        ("/fits/1/id", json!("claude-4.7-5.x")),
        ("/models/0/framing/reply", json!(65536)),
        ("/models/0/tokenizer", json!("o200k_base")),
        ("/models/1/tokenizer", json!("missing")),
        ("/models/1/id", json!(BASE)),
        (
            "/tokenizers/0/assignment/single_user_request/fit",
            json!("o200k_base"),
        ),
        (
            "/tokenizers/1/assignment/raw_text/fit",
            json!("claude-4.7-5.x"),
        ),
        ("/images/0/formula/tile_size", json!(0)),
    ] {
        let mut file: serde_json::Value = serde_json::from_str(FILE).unwrap();
        *file.pointer_mut(path).unwrap() = value;
        assert!(Registry::from_json(&file.to_string()).is_err(), "{path}");
    }
}

#[test]
fn independent_capabilities_and_exclusions() {
    use serde_json::json;
    use stopdividingbyfour_runtime::ImageInput;
    let mut file: serde_json::Value = serde_json::from_str(FILE).unwrap();
    let tokenizers = file["tokenizers"].as_array_mut().unwrap();
    tokenizers.push(json!({"id":"off","family":"unknown","assignment":"disabled"}));
    tokenizers.push(json!({"id":"future","family":"unknown","assignment":"unsupported"}));
    let models = file["models"].as_array_mut().unwrap();
    for (id, prefix, tokenizer) in [
        ("gpt-", true, "o200k_base"),
        ("gpt-future", true, "future"),
        ("gpt-future-off", false, "off"),
        ("gpt-4", false, "off"),
    ] {
        models.push(json!({"id":id,"prefix":prefix,"tokenizer":tokenizer,"reason":"explicit","exact":"unsupported"}));
    }
    file["images"][0]["models"] = json!(["only-image", "gpt-future-off"]);
    file["images"][0]["formula"] = json!({"type":"fixed","tokens":321,"low_tokens":15});
    let estimator = generation(&file);
    assert!(estimator.model("gpt-mine").unwrap().raw_spec().is_some());
    assert!(estimator.model("gpt-mine/sub").is_err());
    let unknown_engine = estimator.model("gpt-future-x").unwrap();
    assert!(!unknown_engine.estimation_disabled());
    assert!(unknown_engine.raw_spec().is_none());
    // A missing text fit can borrow weights without changing the underlying
    // assignment or losing media counters. A disabled fit vetoes substitution.
    let response = |id: &str| {
        let body = json!({"model": id, "input": "hello"});
        estimator.estimate_responses(&body.to_string())
    };
    let fallback = response("unknown-model").unwrap();
    assert!(fallback.tokens.text > 0);
    assert!(!fallback.calibrated);
    for id in ["only-image", "gpt-future-x"] {
        assert_eq!(response(id).unwrap(), fallback);
        assert!(estimator.count_estimate(id, "hello").is_err());
    }
    for id in ["gpt-future-off", "gpt-4"] {
        assert!(matches!(
            response(id),
            Err(stopdividingbyfour_providers::Error::Runtime(
                stopdividingbyfour_runtime::Error::EstimationDisabled { .. }
            ))
        ));
    }
    assert!(Estimator::default()
        .count_estimate("gpt-4", "hello")
        .is_ok());
    assert!(matches!(
        estimator.count_estimate("gpt-4", "hello"),
        Err(stopdividingbyfour_runtime::binding::Error::Runtime(
            stopdividingbyfour_runtime::Error::EstimationDisabled { .. }
        ))
    ));
    let disabled = estimator.model("gpt-future-off").unwrap();
    assert!(disabled.estimation_disabled());
    assert!(disabled.count_estimate("Hello").is_err());
    for id in ["only-image", "gpt-future-off"] {
        let model = estimator.model(id).unwrap();
        assert_eq!(
            model
                .count_image(ImageInput::new(300, 300).unwrap())
                .unwrap(),
            321
        );
    }
}

#[test]
fn raw_reuse_needs_matching_evidence_and_cannot_authorize_request_reuse() {
    use serde_json::json;
    let mut file: serde_json::Value = serde_json::from_str(FILE).unwrap();
    let digest = "a".repeat(64);
    file["fits"][1]["training"]["raw_text"]["counts_sha256"] = json!(digest);
    let mut alias = file["tokenizers"][1].clone();
    alias["id"] = json!("another");
    file["tokenizers"].as_array_mut().unwrap().push(alias);
    assert!(Registry::from_json(&file.to_string()).is_err());
    file["tokenizers"][2]["assignment"]["raw_text"]["matching_raw_counts"] = json!("b".repeat(64));
    assert!(Registry::from_json(&file.to_string()).is_err());
    file["tokenizers"][2]["assignment"]["raw_text"]["matching_raw_counts"] = json!(digest);
    Registry::from_json(&file.to_string()).unwrap();
    file["tokenizers"][2]["assignment"] = file["tokenizers"][0]["assignment"].clone();
    assert!(Registry::from_json(&file.to_string()).is_err());
}

#[test]
fn audio_only_catalog_needs_no_weights_or_tokenizers() {
    use serde_json::json;
    use stopdividingbyfour_runtime::AudioInput;
    let mut file: serde_json::Value = serde_json::from_str(FILE).unwrap();
    for key in ["fits", "tokenizers", "models", "images"] {
        file[key] = json!([]);
    }
    file["audio"] = json!([{
        "id":"local-audio","models":["audio-only"],"prefixes":[],
        "formula":{"type":"linear_rate","tokens_num":17,"tokens_den_ms":1000}
    }]);
    let estimator = generation(&file);
    let model = estimator.model("audio-only").unwrap();
    assert_eq!(model.count_audio(AudioInput::from_secs(2)).unwrap(), 34);
    assert!(estimator.count_estimate("audio-only", "Hi").is_err());
    assert_eq!(estimator.model("gpt-4o").unwrap().registry_version(), None);
    let custom = Estimator::from_json(
        r#"[{"id":"mine","base":"claude-sonnet-5-5"}]"#,
        FieldCase::Snake,
        Some(Registry::from_json(&file.to_string()).unwrap()),
    )
    .unwrap();
    let body = r#"{"model":"mine","messages":[{"role":"user","content":"Hello world"}]}"#;
    assert_eq!(custom.estimate_messages(body).unwrap().total(), 12);
}

#[test]
fn raw_frames_bind_by_id_even_without_an_endpoint_or_trained_weights() {
    use serde_json::json;
    let fetched = Estimator::builder()
        .registry(Registry::from_json(PUBLISHED).unwrap())
        .build()
        .unwrap();
    for estimator in [Estimator::default(), fetched] {
        for (id, first) in [
            ("grok-4.20-0309-non-reasoning", 184),
            ("grok-4.20", 186),
            ("grok-4.3-latest", 192),
            ("grok-build-latest", 1251),
        ] {
            let user = json!({"role":"user","content":"Hello, world 7"});
            let system = json!({"role":"system","content":"Hello, world 7"});
            for (input, overhead) in [
                (json!([user]), first),
                (json!([user, user]), first + 1),
                (json!([system, user]), first + 3),
            ] {
                let body = json!({"model":id,"input":input});
                let estimate = estimator.estimate_responses(&body.to_string()).unwrap();
                assert_eq!(estimate.tokens.overhead, overhead, "{id}");
                assert!(!estimate.calibrated);
            }
        }
        for (model, system, tools) in [
            ("claude-haiku-4-5-20251001", 0, 503),
            ("claude-sonnet-4-6", 1, 504),
        ] {
            let mut body =
                json!({"model":model,"messages":[{"role":"user","content":"Hello, world 7"}]});
            let overhead = |body: &serde_json::Value| {
                estimator
                    .estimate_messages(&body.to_string())
                    .unwrap()
                    .tokens
                    .overhead
            };
            assert_eq!(overhead(&body), 7);
            body["system"] = json!("Hello, world 7");
            assert_eq!(overhead(&body), 7 + system);
            body["tools"] = json!([{"name":"f","input_schema":{"type":"object"}}]);
            assert_eq!(overhead(&body), 7 + system + tools);
            body["tool_choice"] = json!({"type":"auto","disable_parallel_tool_use":true});
            assert_eq!(overhead(&body), 7 + system + tools - 208);
            body["tool_choice"] = json!({"type":"any"});
            assert_eq!(overhead(&body), 7 + system + tools + 92);
            body["tool_choice"] = json!({"type":"tool","name":"f"});
            assert_eq!(overhead(&body), 7 + system + tools + 95);
            body["tool_choice"] = json!({"type":"auto"});
            let call = json!({"type":"tool_use","name":"f","input":{"a":1}});
            body["messages"] = json!([
                {"role":"user","content":"Hello, world 7"},
                {"role":"assistant","content":[call]},
                {"role":"user","content":[{"type":"tool_result","content":"ok"}]}
            ]);
            assert_eq!(overhead(&body), 13 + system + tools + 39 + 13);
            body["messages"][1]["content"] = json!([call, call]);
            assert_eq!(overhead(&body), 13 + system + tools + 25 + 2 * (38 + 13));
            let parallel = overhead(&body);
            body["messages"][1]["content"] = json!([call]);
            let assistant = body["messages"][1].clone();
            body["messages"]
                .as_array_mut()
                .unwrap()
                .insert(2, assistant);
            assert_eq!(overhead(&body), parallel);
        }
    }
}

#[test]
fn grok_parallel_calls_and_replies_use_distinct_boundaries() {
    use serde_json::json;
    let estimator = Estimator::default();
    for (id, first) in [("grok-4.7", 1251), ("grok-4.20", 186)] {
        let call = json!({"type":"function","function":{"name":"f","arguments":"{}"}});
        let reply = json!({"role":"tool","content":"Hello, world 7"});
        for n in 1..=3 {
            let mut messages = vec![
                json!({"role":"user","content":"Hello, world 7"}),
                json!({"role":"assistant","tool_calls":vec![call.clone(); n]}),
            ];
            messages.extend(vec![reply.clone(); n]);
            let body = json!({"model":id,"messages":messages});
            let estimate = estimator
                .estimate_chat_completions(&body.to_string())
                .unwrap();
            // Live Chat usage grew by 13 per pair, including 7 content tokens.
            assert_eq!(estimate.tokens.overhead, first + 8 + 6 * (n - 1));
        }
    }
}

#[test]
fn downloaded_raw_frames_are_validated_and_generation_local() {
    use serde_json::{json, Value};
    let mut file: Value = serde_json::from_str(PUBLISHED).unwrap();
    let index = file["models"]
        .as_array()
        .unwrap()
        .iter()
        .position(|m| m["id"] == "grok-4.7")
        .unwrap();
    let registry = |file: &Value| Registry::from_json(&file.to_string());
    let before = registry(&file).unwrap().model("grok-4.7").unwrap();
    file["models"][index]["raw_frame"] = json!({"grok":42});
    let after = registry(&file).unwrap().model("grok-4.7").unwrap();
    let body: stopdividingbyfour_providers::Responses =
        serde_json::from_value(json!({"model":"grok-4.7","input":"Hello"})).unwrap();
    let request = stopdividingbyfour_providers::ProviderRequest::try_from(body).unwrap();
    assert_eq!(
        after.estimate_request(&request).unwrap().tokens.overhead,
        42
    );
    assert_eq!(
        before.estimate_request(&request).unwrap().tokens.overhead,
        1251
    );
    file["models"][index]["raw_frame"] = Value::Null;
    assert_eq!(
        registry(&file)
            .unwrap()
            .model("grok-4.7")
            .unwrap()
            .estimate_request(&request)
            .unwrap()
            .tokens
            .overhead,
        6
    );
    file["models"][index]["raw_frame"] = json!({"grok":65536});
    assert!(registry(&file).is_err());
    file["models"][index]["raw_frame"] = json!({"grok":42});
    file["request_rule"] = json!("provider-events-v1");
    assert!(registry(&file).is_err());
}
