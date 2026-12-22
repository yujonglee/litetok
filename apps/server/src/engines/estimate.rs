use stopdividingbyfour::{Flattened, Model, Request, TextTokenizer};

use crate::error::ApiError;

#[derive(Clone)]
pub enum EstimateCounter {
    Tokenizer(TextTokenizer),
    /// A model whose estimator covers a whole request, framing included.
    Request(Model),
}

impl EstimateCounter {
    pub fn resolve(compiled: Option<TextTokenizer>, model: Option<&str>) -> Option<Self> {
        if let Some(tokenizer) = compiled {
            return Some(Self::Tokenizer(tokenizer));
        }
        let model = Model::from_id(model?).ok()?;
        model.single_user()?;
        Some(Self::Request(model))
    }

    /// Text and framing tokens. Images are counted the same way for every engine.
    pub fn count(&self, input: &impl Request) -> Result<usize, ApiError> {
        match self {
            Self::Tokenizer(tokenizer) => Ok(tokenizer.count_estimate(Flattened(input))),
            Self::Request(model) => model
                .estimate_request(input)
                .map(|estimate| estimate.tokens.text + estimate.tokens.overhead)
                .map_err(|_| ApiError::Internal),
        }
    }
}
