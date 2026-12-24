use serde_json::json;
use stopdividingbyfour_providers::{Estimator, Registry};

const PUBLISHED: &str = include_str!("../../../apps/registry/public/v1/latest.json");

#[test]
fn cohere_chat_uses_the_model_and_the_leading_system_turn() {
    let downloaded = Estimator::builder()
        .registry(Registry::from_json(PUBLISHED).unwrap())
        .build()
        .unwrap();
    // /v2/chat usage.tokens.input_tokens with one "Hello" token per message.
    for estimator in [Estimator::default(), downloaded] {
        for (model, single, system, conversation) in [
            ("c4ai-aya-expanse-32b", 80, 11, 27),
            ("c4ai-aya-vision-32b", 70, 11, 27),
            ("command-a-03-2025", 496, 531, 551),
            ("command-a-plus-05-2026", 26, 32, 60),
            ("command-a-reasoning-08-2025", 1387, 1422, 1464),
            ("command-r-plus-08-2024", 202, 161, 177),
            ("north-small-translate-1.0", 27, 33, 61),
            ("tiny-aya-global", 365, 399, 419),
        ] {
            let user = json!({"role":"user","content":"Hello"});
            let assistant = json!({"role":"assistant","content":"Hello"});
            let prompt = json!({"role":"system","content":"Hello"});
            for (messages, expected) in [
                (json!([user]), single),
                (json!([prompt, user]), system),
                (
                    json!([prompt, user, assistant, user, assistant, user]),
                    conversation,
                ),
            ] {
                let raw = estimator.count_estimate(model, "Hello").unwrap();
                let turns = messages.as_array().unwrap().len();
                let chat = json!({"model":model,"messages":messages});
                let estimate = estimator
                    .estimate_chat_completions(&chat.to_string())
                    .unwrap();
                assert_eq!(estimate.tokens.overhead, expected - turns, "{model}");
                assert_eq!(estimate.tokens.text, raw * turns, "{model}");
                assert!(!estimate.calibrated);
            }
        }
    }
}

#[test]
fn vision_separates_image_views_from_chat_controls() {
    let url = "data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJ";
    let image = json!({"type":"image_url","image_url":{"url":url}});
    let content = json!([{"type":"text","text":"Hello"},image,image]);
    for (model, overhead) in [
        ("command-a-vision-07-2025", 497),
        ("c4ai-aya-vision-32b", 74),
        ("command-a-plus-05-2026", 27),
    ] {
        let chat = json!({"model":model,"messages":[{"role":"user","content":content}]});
        let estimate = Estimator::default()
            .estimate_chat_completions(&chat.to_string())
            .unwrap();
        assert_eq!(estimate.tokens.overhead, overhead);
        assert_eq!(estimate.tokens.image, 518);
    }
}

#[test]
fn functions_replace_the_default_wrapper_only_on_the_measured_turn() {
    let tool = json!({"type":"function","function":{"name":"hello","description":"Hello",
        "parameters":{"type":"object","properties":{}}}});
    let estimator = Estimator::default();
    for (model, wrapper) in [
        ("command-a-03-2025", 1386),
        ("command-a-plus-05-2026", 199),
        ("command-r-plus-08-2024", 843),
        ("command-a-reasoning-08-2025", 1396),
        ("north-mini-code-1.0", 36),
    ] {
        let chat =
            json!({"model":model,"messages":[{"role":"user","content":"Hello"}],"tools":[tool]});
        let estimate = estimator
            .estimate_chat_completions(&chat.to_string())
            .unwrap();
        assert_eq!(estimate.tokens.overhead, wrapper);
        assert_eq!(
            estimate.tokens.text,
            estimator.count_estimate(model, "Hello").unwrap()
                + estimator.count_estimate(model, tool.to_string()).unwrap()
        );
    }
}

#[test]
fn single_turn_prompt_settings_select_an_alternative_wrapper() {
    let estimator = Estimator::default();
    let doc = json!({"data":{"text":"Hello"}});
    for (setting, wrapper, texts) in [
        (json!({"documents":[]}), 1386, 1),
        (json!({"documents":[doc]}), 1654, 2),
        (json!({"documents":[doc, doc]}), 1663, 3),
        (json!({"thinking":{"type":"disabled"}}), 495, 1),
        (json!({"safety_mode":"STRICT"}), 1393, 1),
        (json!({"response_format":{"type":"json_object"}}), 1450, 1),
    ] {
        let model = "command-a-reasoning-08-2025";
        let mut chat = json!({"model":model,"messages":[{"role":"user","content":"Hello"}]});
        chat.as_object_mut()
            .unwrap()
            .extend(setting.as_object().unwrap().clone());
        let estimate = estimator
            .estimate_chat_completions(&chat.to_string())
            .unwrap();
        assert_eq!(estimate.tokens.overhead, wrapper);
        assert_eq!(
            estimate.tokens.text,
            texts * estimator.count_estimate(model, "Hello").unwrap()
        );
        assert!(!estimate.calibrated);
    }
}

#[test]
fn combined_settings_use_generic_framing_and_keep_document_text() {
    let estimator = Estimator::default();
    let chat = json!({"model":"command-a-03-2025","messages":[{"role":"user","content":"Hello"}],
        "documents":[{"data":{"text":"A longer document with several words."}}], "safety_mode":"STRICT"});
    let estimate = estimator
        .estimate_chat_completions(&chat.to_string())
        .unwrap();
    assert!(estimate.tokens.overhead < 495);
    assert!(estimate.tokens.text > 3);
}

#[test]
fn older_contracts_reject_the_new_rules() {
    for (new, previous) in [
        ("provider-events-v2-cohere", "provider-events-v2"),
        ("media-v2-cohere", "media-v2"),
    ] {
        assert!(Registry::from_json(&PUBLISHED.replacen(new, previous, 1)).is_err());
    }
}
