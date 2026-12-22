use stopdividingbyfour::{Countable, Flattened, Item, Model, Request, TextTokenizer};

use crate::error::ApiError;
use stopdividingbyfour_registry::{EstimatorPolicy, Scope};

#[derive(Clone)]
pub enum EstimateCounter {
    Tokenizer(TextTokenizer),
    /// A model whose estimator covers a whole request, framing included.
    Request(Model),
}

impl EstimateCounter {
    pub fn resolve(policy: &EstimatorPolicy, model: Option<&str>) -> Option<Self> {
        match policy.scope {
            Scope::RawText => TextTokenizer::from_name(&policy.id)
                .ok()
                .map(Self::Tokenizer),
            Scope::SingleUserRequest => {
                let model = Model::from_id(model?).ok()?;
                model.request_model()?;
                Some(Self::Request(model))
            }
        }
    }

    /// Text and framing tokens. Images are counted the same way for every engine.
    pub fn count(&self, input: &impl Request) -> Result<usize, ApiError> {
        match self {
            Self::Tokenizer(tokenizer) => Ok(tokenizer.count_estimate(Flattened(input))),
            Self::Request(model) if is_loose_texts(input) => {
                let model = model.request_model().ok_or(ApiError::Internal)?;
                let mut tokens = 0;
                Flattened(input).texts(&mut |text| {
                    tokens += model.try_estimate_bytes(text.as_bytes()).unwrap_or(0)
                });
                Ok(tokens)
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
