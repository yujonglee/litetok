use stopdividingbyfour::{request_estimator, Countable, SingleUserEstimator, TextTokenizer};

#[derive(Clone)]
pub enum EstimateCounter {
    Tokenizer(TextTokenizer),
    Request(&'static SingleUserEstimator<'static>),
}

impl EstimateCounter {
    pub fn resolve(compiled: Option<TextTokenizer>, model: Option<&str>) -> Option<Self> {
        if let Some(tokenizer) = compiled {
            return Some(Self::Tokenizer(tokenizer));
        }
        model.and_then(request_estimator).map(Self::Request)
    }

    pub fn count(&self, input: &(impl Countable + ?Sized)) -> usize {
        match self {
            Self::Tokenizer(tokenizer) => tokenizer.count_estimate(input),
            Self::Request(estimator) => {
                let mut total = 0usize;
                input.texts(&mut |text| {
                    if let Some(tokens) = estimator.estimate(text) {
                        total += tokens;
                    }
                });
                total
            }
        }
    }
}
