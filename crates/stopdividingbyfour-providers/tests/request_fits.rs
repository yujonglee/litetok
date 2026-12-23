use rstest::rstest;
use serde_json::{json, Value};
use stopdividingbyfour_providers::{
    count_messages_body, estimate_messages, ChatMessage, CountInput, Estimator, Messages,
    ProviderRequest, Registry,
};
use stopdividingbyfour_runtime::{
    estimate_text, CountProvider, Error, Framing, Message, Model, TokenBreakdown,
};

const SONNET: &str = "claude-sonnet-5-5";
const OPUS: &str = "claude-opus-4-7";
const FILE: &str = include_str!("registry.json");

#[rstest]
#[case(SONNET, &["Hi", "", "Hi"])]
#[case(SONNET, &[])]
#[case("gpt-4o", &["Hello", " world"])]
fn raw_batches_sum_independent_estimates(#[case] id: &str, #[case] texts: &[&str]) {
    let model = Model::from_id(id).unwrap();
    let input = CountInput::Texts(texts.iter().map(|s| s.to_string()).collect());
    let estimate = model.estimate_request(&input).unwrap();
    let text = texts
        .iter()
        .map(|s| estimate_text(id, s).unwrap().count)
        .sum();
    assert_eq!(
        estimate.tokens,
        TokenBreakdown {
            text,
            ..Default::default()
        }
    );
    assert!(!estimate.calibrated);
    if id == SONNET {
        assert!(model.count_estimate("Hi").is_err());
    }
}

#[test]
fn disabled_raw_estimates_do_not_fall_back() {
    let mut file: Value = serde_json::from_str(FILE).unwrap();
    file["tokenizers"]
        .as_array_mut()
        .unwrap()
        .push(json!({"id":"off","family":"unknown","assignment":"disabled"}));
    file["models"].as_array_mut().unwrap().push(
        json!({"id":"disabled","prefix":false,"tokenizer":"off","reason":"explicit","exact":"unsupported"}),
    );
    let registry = Registry::from_json(&file.to_string()).unwrap();
    let model = registry.model("disabled").unwrap();
    assert!(matches!(
        model.estimate_request(CountInput::Texts(vec!["Hi".into()])),
        Err(Error::EstimationDisabled { .. })
    ));
}

#[rstest]
#[case(0)]
#[case(1)]
#[case(2)]
fn leading_system_blocks_match_the_anthropic_body(#[case] count: usize) {
    let mut messages = vec![
        Message {
            role: "system",
            content: "s",
            name: None
        };
        count
    ];
    messages.push(Message {
        role: "user",
        content: "Hi",
        name: None,
    });
    let body = count_messages_body(CountProvider::Anthropic, OPUS, &messages).unwrap();
    let expected = estimate_messages(std::str::from_utf8(&body).unwrap()).unwrap();
    let input = CountInput::Messages(
        messages
            .iter()
            .map(|m| ChatMessage {
                role: m.role.into(),
                content: m.content.into(),
                name: None,
            })
            .collect(),
    );
    let model = Model::from_id(OPUS).unwrap();
    assert_eq!(model.estimate_request(&input).unwrap(), expected);
    let chat = stopdividingbyfour_runtime::Messages {
        messages: &messages,
        framing: Framing::OPENAI,
    };
    assert_eq!(model.estimate_request(chat).unwrap(), expected);
}

#[rstest]
#[case(json!({}), true)]
#[case(json!({"thinking":{"type":"adaptive"}}), false)]
#[case(json!({"output_config":{"effort":"low"}}), false)]
fn settings_affect_calibration_on_direct_handles(
    #[case] mut body: Value,
    #[case] calibrated: bool,
) {
    body["model"] = json!(SONNET);
    body["messages"] = json!([{"role":"user","content":"Hi"}]);
    let expected = estimate_messages(&body.to_string()).unwrap();
    assert_eq!(expected.calibrated, calibrated);
    let messages: Messages = serde_json::from_value(body).unwrap();
    let request = ProviderRequest::try_from(messages).unwrap();
    let model = Model::from_id(SONNET).unwrap();
    assert_eq!(model.estimate_request(&request).unwrap(), expected);
    assert_eq!(model.estimate_request(request).unwrap(), expected);
}

#[test]
fn a_smaller_target_frame_caps_the_text_component() {
    let mut file: Value = serde_json::from_str(FILE).unwrap();
    file["fits"][0]["training"]["single_user_request"]["trained"]["reply"] = 16.into();
    let registry = Registry::from_json(&file.to_string()).unwrap();
    let estimator = Estimator::builder().registry(registry).build().unwrap();
    let model = estimator.model(SONNET).unwrap();
    let text = "Hello world";
    let total = model
        .request_model()
        .unwrap()
        .try_estimate_bytes(text.as_bytes())
        .unwrap();
    assert_eq!(total, 2);
    let body = json!({"model":SONNET,"messages":[{"role":"user","content":text}]});
    let estimate = estimator.estimate_messages(&body.to_string()).unwrap();
    assert_eq!(estimate.tokens.text, total);
    assert_eq!(estimate.tokens.overhead, 0);
    assert_eq!(estimate.total(), total);
}
