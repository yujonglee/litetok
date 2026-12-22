use stopdividingbyfour::{
    Countable, Flattened, Framing, Item, Message, Messages, Model, ModelSpec, Request,
    TextTokenizer,
};

use crate::error::ApiError;
use stopdividingbyfour_registry::{EstimatorPolicy, Scope};

#[derive(Clone)]
pub enum EstimateCounter {
    Tokenizer(TextTokenizer),
    /// A model whose estimator covers a whole request, framing included.
    Request(Model),
}

impl EstimateCounter {
    pub fn resolve(policy: &EstimatorPolicy, model: Option<(&str, &ModelSpec)>) -> Option<Self> {
        match policy.scope {
            Scope::RawText => TextTokenizer::all()
                .find(|t| t.estimator().as_str() == policy.id)
                .map(Self::Tokenizer),
            Scope::SingleUserRequest => {
                let (id, spec) = model?;
                let model = Model::from_spec(id, spec).ok()?;
                if model.request_model()?.estimator.id.as_str() != policy.train_on {
                    return None;
                }
                Some(Self::Request(model))
            }
        }
    }

    /// Text and framing tokens. Images are counted the same way for every engine.
    pub fn count(&self, input: &impl Request) -> Result<usize, ApiError> {
        match self {
            Self::Tokenizer(tokenizer) => Ok(tokenizer.count_estimate(Flattened(input))),
            Self::Request(model) if is_loose_texts(input) => {
                let mut tokens = Ok(0);
                Flattened(input).texts(&mut |text| {
                    let Ok(total) = tokens else { return };
                    if text.is_empty() {
                        return;
                    }
                    let message = Message {
                        role: "user",
                        name: None,
                        content: text,
                    };
                    let request = Messages {
                        messages: &[message],
                        framing: Framing::NONE,
                    };
                    tokens = model
                        .estimate_request(request)
                        .map(|estimate| total + estimate.total())
                        .map_err(|_| ApiError::Internal);
                });
                tokens
            }
            Self::Request(model) => model
                .estimate_request(input)
                .map(|estimate| estimate.tokens.text + estimate.tokens.overhead)
                .map_err(|_| ApiError::Internal),
        }
    }
}

/// Whether the input is independent texts, each its own request, and not one conversation.
fn is_loose_texts(input: &impl Request) -> bool {
    let mut loose = true;
    input.visit(&mut |item| loose &= matches!(item, Item::Part(_)));
    loose
}
