#![cfg(all(feature = "estimate", feature = "all-tokenizers"))]

use rstest::rstest;
use stopdividingbyfour_runtime::{
    request_estimator, ContentPart, Error, Framing, ImageInput, Item, Message, Messages, Modality,
    Model, Request,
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
        Some(estimate.total()),
        request_estimator(CLAUDE).unwrap().estimate(content)
    );
    assert!(estimate.calibrated);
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
