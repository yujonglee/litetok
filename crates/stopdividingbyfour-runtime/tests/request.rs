#![cfg(all(feature = "estimate", feature = "all-tokenizers"))]

use rstest::rstest;
use stopdividingbyfour_registry::ModelCatalog;
use stopdividingbyfour_runtime::{
    request_estimator, request_model, request_models, ContentPart, Error, Framing, ImageInput,
    Item, Message, Messages, Modality, Model, Request, ToolChoice,
};

const CLAUDE: &str = "claude-sonnet-5-5";
const USER: Item<'static> = Item::Message {
    role: "user",
    name: None,
};

struct Items<'a>(&'a [Item<'a>]);

impl Request for Items<'_> {
    fn framing(&self) -> Framing {
        Framing::OPENAI
    }

    fn visit(&self, each: &mut dyn FnMut(Item<'_>)) {
        self.0.iter().for_each(|&item| each(item));
    }
}

#[test]
fn resolved_role_cost_is_independent_of_the_model_name() {
    let spec = stopdividingbyfour_runtime::ModelSpec::text("cl100k_base").unwrap();
    let turns = [USER, text("x")];
    let overridden = Model::from_spec("mistral-large-4", &spec).unwrap();
    assert_eq!(
        overridden.estimate_request(Items(&turns)).unwrap().total(),
        8
    );
    let private = Model::from_spec("private", &spec.with_mistral_framing(11)).unwrap();
    assert_eq!(private.estimate_request(Items(&turns)).unwrap().total(), 12);
}

#[test]
fn an_alias_of_a_custom_handle_inherits_its_effective_frame() {
    use stopdividingbyfour_runtime::CustomModel;
    let mut custom = CustomModel::new("private", CLAUDE).unwrap();
    custom.framing.reply = 16;
    let base = Model::from_custom(&custom).unwrap();
    let alias = CustomModel::from_base("alias", base).unwrap();
    assert_eq!(alias.try_estimate_bytes(b"Hello world").unwrap(), 22);
    let bound = Model::from_spec(alias.id(), &alias.spec().unwrap()).unwrap();
    let estimate = bound
        .estimate_request(Items(&[USER, text("Hello world")]))
        .unwrap();
    assert_eq!(estimate.total(), 22);
}

#[test]
fn disabling_text_keeps_only_the_assigned_media() {
    use stopdividingbyfour_runtime::{text_estimator_for_spec, ModelSpec};
    let image = Model::from_id("gpt-4o").unwrap().image().unwrap();
    let spec = ModelSpec::default()
        .with_image(image.id())
        .with_assignment(None);
    assert!(text_estimator_for_spec(&spec).is_none());
    let model = Model::from_spec("gpt-4o", &spec).unwrap();
    assert!(model.image().is_some());
    assert!(model.estimate_request(Items(&[USER, text("hi")])).is_err());
}

#[test]
fn custom_spec_preserves_explicit_media_independently_of_the_request_fit() {
    use stopdividingbyfour_runtime::{CustomModel, ModelSpec};
    let text_only = ModelSpec::request(CLAUDE).unwrap();
    let other = Model::from_id("gpt-4o").unwrap().image().unwrap();
    let with_image = text_only.clone().with_image(other.id());
    for spec in [text_only, with_image] {
        let base = Model::from_spec("local", &spec).unwrap();
        let custom = CustomModel::from_base("alias", base).unwrap();
        let rebound = Model::from_spec(custom.id(), &custom.spec().unwrap()).unwrap();
        assert_eq!(rebound.image().map(|image| image.name()), spec.image());
        assert!(rebound.audio().is_none());
    }
}

fn text(text: &str) -> Item<'_> {
    Item::Part(ContentPart::Text(text))
}

#[rstest]
#[case::short("Hello, Claude")]
#[case::long("The quick brown fox jumps over the lazy dog. 12345\n\tfn main() {}")]
fn single_user_message_matches_the_single_user_estimator(#[case] content: &str) {
    let estimate = Model::from_id(CLAUDE)
        .unwrap()
        .estimate_request(Items(&[USER, text(content)]))
        .unwrap();
    assert_eq!(
        estimate.total(),
        request_model(CLAUDE)
            .unwrap()
            .try_estimate_bytes(content.as_bytes())
            .unwrap()
    );
    assert!(estimate.calibrated);
}

#[rstest]
fn the_tokenizer_family_shares_one_estimator() {
    let catalog = ModelCatalog::read(ModelCatalog::bundled_dir()).unwrap();
    let mut family: Vec<_> = catalog
        .models()
        .filter(|(_, tokenizer)| tokenizer.as_str() == "claude-4.7-5.x")
        .map(|(model, _)| model)
        .collect();
    family.sort_unstable();
    let models: Vec<_> = request_models()
        .iter()
        .map(|model| model.id.as_str())
        .collect();
    assert_eq!(models, family);
    assert!(models.len() > 1);
    let items = Items(&[USER, text("Hello, Claude")]);
    let measured = Model::from_id(CLAUDE)
        .unwrap()
        .estimate_request(items)
        .unwrap();
    for model in models {
        let items = Items(&[USER, text("Hello, Claude")]);
        let estimate = Model::from_id(model)
            .unwrap()
            .estimate_request(items)
            .unwrap();
        assert_eq!(estimate.tokens.text, measured.tokens.text, "{model}");
        assert_eq!(estimate.calibrated, model == CLAUDE, "{model}");
    }
}

#[rstest]
#[case::sonnet_5_5("claude-sonnet-5-5", 8, 10, 286, 286)]
#[case::opus_5("claude-opus-5", 6, 8, 286, 286)]
#[case::sonnet_5("claude-sonnet-5", 6, 8, 354, 354)]
#[case::opus_4_7("claude-opus-4-7", 11, 16, 675, 404)]
fn each_model_adds_its_own_framing(
    #[case] model: &str,
    #[case] one_message: usize,
    #[case] two_messages: usize,
    #[case] tools: usize,
    #[case] serial_tools: usize,
) {
    let request = request_model(model).unwrap();
    assert_eq!(
        request.try_estimate_bytes(b"Hello, Claude"),
        Ok(5 + one_message)
    );
    // The compatibility API always includes the training model's eight tokens.
    assert_eq!(
        request_estimator(model).unwrap().estimate("Hello, Claude"),
        Some(13)
    );
    let model = Model::from_id(model).unwrap();
    let overhead = |items: &[Item<'_>]| {
        let estimate = model.estimate_request(Items(items)).unwrap();
        estimate.tokens.overhead
    };
    let serial = Item::ToolChoice(ToolChoice::Serial);
    assert_eq!(overhead(&[USER, text("Hi")]), one_message);
    assert_eq!(overhead(&[USER, text("Hi"), USER]), two_messages);
    assert_eq!(overhead(&[Item::System, USER, text("Hi")]), one_message + 1);
    assert_eq!(
        overhead(&[Item::Tool("{}"), Item::Tool("{}"), USER]),
        one_message + tools
    );
    assert_eq!(
        overhead(&[Item::Tool("{}"), serial, USER]),
        one_message + serial_tools
    );
    assert_eq!(overhead(&[serial, USER]), one_message);
}

#[rstest]
#[case::one(&[2], 24 + 2 * 15)]
#[case::several(&[0, 1, 3], 7 + 3 * 42 + 4 * 15)]
fn tool_calls_in_one_message_share_a_turn(#[case] calls: &[usize], #[case] expected: usize) {
    let model = Model::from_id(CLAUDE).unwrap();
    let mut items = vec![USER];
    let plain = model.estimate_request(Items(&items)).unwrap();
    items.extend(calls.iter().map(|&inputs| Item::ToolCall { inputs }));
    let estimate = model.estimate_request(Items(&items)).unwrap();
    assert_eq!(estimate.total(), plain.total() + expected);
}

#[rstest]
fn every_request_model_has_measured_or_assumed_framing() {
    for model in request_models() {
        assert_ne!(model.framing.0, Framing::NONE, "{}", model.id.as_str());
    }
}

#[rstest]
#[case::untrained("claude-sonnet-4-6")]
#[case::raw_text_only("gpt-6-astra")]
#[case::unknown("claude-opus-5-5-unknown")]
fn models_outside_the_family_have_no_estimator(#[case] model: &str) {
    assert!(request_model(model).is_none());
}

#[rstest]
fn splitting_a_message_does_not_repeat_framing() {
    let model = Model::from_id(CLAUDE).unwrap();
    let whole = model
        .estimate_request(Items(&[USER, text("Hello, Claude")]))
        .unwrap();
    let split = model
        .estimate_request(Items(&[USER, text("Hello,"), text(" Claude")]))
        .unwrap();
    assert_eq!(split.tokens.overhead, whole.tokens.overhead);
    assert!(split.total().abs_diff(whole.total()) <= 1);
    assert!(!split.calibrated);
}

#[rstest]
#[case::system(&[Item::System, text("Be brief."), USER, text("Hi")])]
#[case::tool(&[Item::Tool("{}"), USER, text("Hi")])]
#[case::turns(&[USER, text("Hi"), USER, text("Hi")])]
#[case::empty(&[USER, text("")])]
#[case::assistant(&[Item::Message { role: "assistant", name: None }, text("Hi")])]
fn other_shapes_are_not_calibrated(#[case] items: &[Item<'_>]) {
    let estimate = Model::from_id(CLAUDE)
        .unwrap()
        .estimate_request(Items(items))
        .unwrap();
    assert!(!estimate.calibrated);
    assert!(estimate.total() > 0);
}

#[rstest]
fn images_add_to_the_same_request() {
    let model = Model::from_id(CLAUDE).unwrap();
    let image = ImageInput::new(800, 600).unwrap();
    let plain = model
        .estimate_request(Items(&[USER, text("What is this?")]))
        .unwrap();
    let estimate = model
        .estimate_request(Items(&[
            USER,
            text("What is this?"),
            Item::Part(ContentPart::Image(image)),
        ]))
        .unwrap();
    assert_eq!(estimate.tokens.image, model.count_image(image).unwrap());
    assert_eq!(estimate.total(), plain.total() + estimate.tokens.image);
    assert!(!estimate.calibrated);
}

#[rstest]
fn tokenizer_models_count_each_text_and_add_framing() {
    let model = Model::from_id("gpt-4o").unwrap();
    let messages = Messages {
        messages: &[
            Message {
                role: "system",
                name: None,
                content: "You are helpful.",
            },
            Message {
                role: "user",
                name: Some("ana"),
                content: "Hello, world!",
            },
        ],
        framing: Framing::OPENAI,
    };
    let estimate = model.estimate_request(messages).unwrap();
    assert_eq!(estimate.tokens, model.count_estimate(messages).unwrap());
    assert_eq!(estimate.tokens.overhead, 3 * 2 + 1 + 3);
    assert!(!estimate.calibrated);
}

#[rstest]
fn an_empty_chat_still_primes_the_reply() {
    let model = Model::from_id("gpt-4o").unwrap();
    let messages = Messages {
        messages: &[],
        framing: Framing::OPENAI,
    };
    let estimate = model.estimate_request(messages).unwrap();
    assert_eq!(estimate.tokens, model.count_estimate(messages).unwrap());
    assert_eq!(estimate.total(), 3);
}

#[rstest]
fn media_errors_follow_modality_order_even_when_parts_are_reversed() {
    use stopdividingbyfour_runtime::{AudioInput, ModelSpec, VideoInput};

    let spec = ModelSpec::text("cl100k_base").unwrap();
    let model = Model::from_spec("text-only", &spec).unwrap();
    let parts = [
        ContentPart::Video(VideoInput::from_secs(1)),
        ContentPart::Audio(AudioInput::from_secs(1)),
        ContentPart::Image(ImageInput::new(32, 32).unwrap()),
    ];
    let unsupported = |modality| Error::UnsupportedModality {
        model: model.id().into(),
        modality,
    };
    for (len, modality) in [
        (3, Modality::Image),
        (2, Modality::Audio),
        (1, Modality::Video),
    ] {
        let input = &parts[..len];
        assert_eq!(model.count_estimate(input), Err(unsupported(modality)));
    }
    #[cfg(feature = "sniff")]
    assert_eq!(
        model.count_image_bytes(&[], stopdividingbyfour_runtime::ImageDetail::Auto),
        Err(unsupported(Modality::Image))
    );
}

#[rstest]
fn unsupported_media_is_an_error() {
    let audio = stopdividingbyfour_runtime::AudioInput::from_secs(1);
    let err = Model::from_id(CLAUDE)
        .unwrap()
        .estimate_request(Items(&[USER, Item::Part(ContentPart::Audio(audio))]))
        .unwrap_err();
    assert_eq!(
        err,
        Error::UnsupportedModality {
            model: CLAUDE.into(),
            modality: Modality::Audio,
        }
    );
}

#[test]
fn private_aliases_are_uncalibrated_and_lookup_errors_stop_resolution() {
    use stopdividingbyfour_runtime::{BundledCatalog, ModelRegistry, ModelSpec, ResolveError};
    let private = |id: &str| -> std::io::Result<Option<ModelSpec>> {
        match id {
            "internal/chat" => Ok(ModelSpec::request(CLAUDE)),
            "gpt-4o" => Err(std::io::ErrorKind::TimedOut.into()),
            _ => Ok(None),
        }
    };
    let registry = private.or(BundledCatalog.map_err(|never| match never {}));
    let alias = Model::from_registry("internal/chat", &registry).unwrap();
    let estimate = alias
        .estimate_request(Items(&[USER, text("hello")]))
        .unwrap();
    assert!(!estimate.calibrated);
    assert_eq!(
        estimate.total(),
        request_model(CLAUDE)
            .unwrap()
            .try_estimate_bytes(b"hello")
            .unwrap()
    );
    assert!(
        matches!(Model::from_registry("gpt-4o", &registry), Err(ResolveError::Lookup(err)) if err.kind() == std::io::ErrorKind::TimedOut)
    );
    let opus = Model::from_registry("claude-opus-4-7", &registry).unwrap();
    assert_eq!(
        opus.estimate_request(Items(&[USER, text("hello")]))
            .unwrap()
            .total(),
        13
    );
}

#[test]
fn registry_specs_keep_assignments_separate_from_tokenizer_names() {
    use stopdividingbyfour_runtime::{BundledCatalog, ModelRegistry, ModelSpec};
    let spec = BundledCatalog
        .lookup("meta-llama/Llama-3.3-70B-Instruct")
        .unwrap()
        .unwrap();
    assert_eq!(spec.tokenizer(), Some("llama3.3"));
    assert_eq!(spec.estimator(), Some("llama3"));
    assert!(!spec.allows_exact());
    let disabled = ModelSpec::text("llama3").unwrap().with_assignment(None);
    assert!(Model::from_spec("private/disabled", &disabled).is_err());
}

#[test]
fn static_video_survives_request_flattening_and_custom_model_binding() {
    use stopdividingbyfour_runtime::{CustomModel, ModelSpec, VideoCounter, VideoInput};
    let counter = VideoCounter::from_model("gemini-3.5-flash").unwrap();
    let spec = ModelSpec::request(CLAUDE).unwrap().with_video(counter.id());
    let custom =
        CustomModel::from_base("alias", Model::from_spec("local", &spec).unwrap()).unwrap();
    let model = Model::from_spec(custom.id(), &custom.spec().unwrap()).unwrap();
    let video = Item::Part(ContentPart::Video(VideoInput::from_secs(2)));
    let result = model
        .estimate_request(Items(&[USER, text("Describe"), video]))
        .unwrap();
    assert_eq!(result.tokens.video, 200);
    assert_eq!(result.tokens.audio, 0);
    assert!(!result.calibrated);
}
