use stopdividingbyfour::{Model, ModelSpec, Request, RequestFrame, TextTokenizer};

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

    /// Text and framing tokens. Media is counted the same way for every engine.
    pub fn count(&self, frame: RequestFrame, input: &impl Request) -> Result<usize, ApiError> {
        match self {
            Self::Tokenizer(tokenizer) => Ok(tokenizer.count_estimate(frame.flatten(input))),
            Self::Request(model) => model
                .estimate_request(input)
                .map(|estimate| estimate.tokens.text + estimate.tokens.overhead)
                .map_err(|_| ApiError::Internal),
        }
    }
}
