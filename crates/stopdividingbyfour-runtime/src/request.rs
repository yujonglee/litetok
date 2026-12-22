use stopdividingbyfour_core::SingleUserEstimator;
use stopdividingbyfour_registry::ModelId;

use crate::{model, ContentPart, Flattened, Item, Model, Request, Result, TokenBreakdown};

/// A provider model and the single-user-message estimator that covers it.
#[derive(Debug)]
pub struct RequestModel {
    /// The provider model ID.
    pub id: ModelId<'static>,
    /// Trained on the counts of [`SingleUserEstimator::id`], which may be another model that uses
    /// the same tokenizer.
    pub estimator: &'static SingleUserEstimator<'static>,
}

impl RequestModel {
    /// Whether the estimator was trained on this model's own counts.
    #[inline]
    pub fn is_measured(&self) -> bool {
        self.id == self.estimator.id
    }
}

/// Every provider model with a single-user-message estimator, sorted by ID.
#[inline]
pub fn request_models() -> &'static [RequestModel] {
    &model::REQUEST_MODELS
}

/// Looks up a provider model with a single-user-message estimator by its exact ID.
#[inline]
pub fn request_model(model: &str) -> Option<&'static RequestModel> {
    let models = request_models();
    models
        .binary_search_by(|m| m.id.as_str().cmp(model))
        .ok()
        .map(|i| &models[i])
}

/// Every single-user-message estimator compiled in, sorted by the provider model it was trained on.
#[inline]
pub fn request_estimators() -> &'static [SingleUserEstimator<'static>] {
    &model::REQUESTS
}

/// Looks up the single-user-message estimator for an exact provider model ID. Models that share a
/// tokenizer share an estimator.
#[inline]
pub fn request_estimator(model: &str) -> Option<&'static SingleUserEstimator<'static>> {
    request_model(model).map(|model| model.estimator)
}

/// Estimated input tokens of a whole [`Request`], from [`Model::estimate_request`].
#[derive(Clone, Copy, Debug, Default, Eq, Hash, PartialEq)]
pub struct RequestEstimate {
    /// Tokens by kind. Roles, names and tools count as text.
    pub tokens: TokenBreakdown,
    /// Whether the estimator was trained on provider counts of this model for requests with this
    /// shape. When false, framing is an approximation.
    pub calibrated: bool,
}

impl RequestEstimate {
    /// Sum of all token kinds.
    #[inline]
    pub const fn total(self) -> usize {
        self.tokens.total()
    }
}

impl Model {
    /// Estimates the input tokens of a whole request.
    ///
    /// A model with a [`single_user`](Self::single_user) estimator scores all the texts together,
    /// since that estimator already includes the framing of one message; each further message adds
    /// [`Framing::per_message`](crate::Framing::per_message). Any other model counts each text with
    /// its tokenizer and adds [`Request::framing`].
    ///
    /// # Panics
    ///
    /// If the texts are longer than `i32::MAX` bytes.
    pub fn estimate_request(&self, request: impl Request) -> Result<RequestEstimate> {
        match self.single_user() {
            Some(estimator) => self.estimate_joint(estimator, request),
            None => Ok(RequestEstimate {
                tokens: self.count_estimate(Flattened(request))?,
                calibrated: false,
            }),
        }
    }

    fn estimate_joint(
        &self,
        estimator: &SingleUserEstimator<'_>,
        request: impl Request,
    ) -> Result<RequestEstimate> {
        let mut joint = estimator.joint();
        let mut shape = Shape::default();
        request.visit(&mut |item| {
            shape.see(item);
            let text = match item {
                Item::Part(ContentPart::Text(text)) | Item::Tool(text) => text,
                Item::Message {
                    name: Some(name), ..
                } => name,
                _ => return,
            };
            joint
                .try_add(text)
                .expect("text is longer than the estimator accepts");
        });

        let total = joint.total();
        let base = joint.framing().min(total);
        let mut tokens = TokenBreakdown {
            text: total - base,
            overhead: base + request.framing().per_message * shape.messages.saturating_sub(1),
            ..TokenBreakdown::default()
        };
        self.add_media(&Flattened(request), &mut tokens)?;
        Ok(RequestEstimate {
            tokens,
            calibrated: estimator.id.as_str() == self.id() && shape.is_single_user_text(),
        })
    }
}

/// What a request contains, to compare with what an estimator was trained on.
#[derive(Default)]
struct Shape {
    messages: usize,
    texts: usize,
    other: bool,
}

impl Shape {
    fn see(&mut self, item: Item<'_>) {
        match item {
            Item::Message {
                role: "user",
                name: None,
            } => self.messages += 1,
            Item::Message { .. } => {
                self.messages += 1;
                self.other = true;
            }
            Item::Part(ContentPart::Text(text)) if !text.is_empty() => self.texts += 1,
            _ => self.other = true,
        }
    }

    fn is_single_user_text(&self) -> bool {
        self.messages == 1 && self.texts == 1 && !self.other
    }
}
