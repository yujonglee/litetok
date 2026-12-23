use stopdividingbyfour_core::{EstimateError, SingleUserEstimator};
use stopdividingbyfour_registry::{Framing, ModelId};

use crate::model_handle::sum_texts;
use crate::{model, ContentPart, FramedItems, Item, Model, Request, Result, TokenBreakdown};

/// Measured text framing for a Gemini model in the bundled catalog.
pub fn gemini_framing(model: &str) -> Option<crate::GeminiFraming> {
    let frames = model::GEMINI_FRAMINGS;
    let i = frames.binary_search_by_key(&model, |&(id, _)| id).ok()?;
    Some(frames[i].1)
}

/// A provider model and the single-user-message estimator that covers it.
#[derive(Clone, Copy, Debug)]
pub struct RequestModel<'a> {
    /// The provider model ID.
    pub id: ModelId<'a>,
    /// Totals from this estimator include the framing of its training model
    /// ([`SingleUserEstimator::id`]). Use [`Self::try_estimate_bytes`] for this model's framing.
    pub estimator: SingleUserEstimator<'a>,
    /// The fixed tokens this model adds around a request.
    pub framing: &'a crate::TargetFrame,
}

impl RequestModel<'_> {
    /// Whether the estimator was trained on this model's own counts.
    #[inline]
    pub fn is_measured(&self) -> bool {
        self.id == self.estimator.id
    }

    /// Whether both the target ID and target framing match the label source.
    pub fn matches_training(&self) -> bool {
        self.is_measured() && self.framing.0 == self.estimator.trained.0
    }

    /// Estimated input tokens of one nonempty user message, as UTF-8 bytes. Invalid sequences are
    /// counted byte by byte.
    pub fn try_estimate_bytes(&self, text: &[u8]) -> Result<usize, EstimateError> {
        let tokens = self.estimator.try_estimate_bytes(text)?;
        Ok(self.reframe(tokens, &FramedItems::default()))
    }

    /// Replaces the framing of one message of the model the estimator was trained on, which
    /// `tokens` includes, with this model's framing of `items`. At least one token remains, since
    /// the estimator can score unusual text below its own framing.
    pub fn reframe(&self, tokens: usize, items: &FramedItems) -> usize {
        self.reframe_as(self.framing, tokens, items)
    }

    /// [`reframe`](Self::reframe) with another model's `framing`.
    pub fn reframe_as(&self, framing: &Framing, tokens: usize, items: &FramedItems) -> usize {
        let mut items = *items;
        items.messages = items.messages.max(1);
        let baseline = self.estimator.trained.0;
        let trained = baseline.per_message + baseline.reply;
        tokens
            .saturating_add(items.overhead(framing))
            .saturating_sub(trained)
            .max(1)
    }
}

/// Every provider model with a single-user-message estimator, sorted by ID.
#[inline]
pub fn request_models() -> &'static [RequestModel<'static>] {
    &model::REQUEST_MODELS
}

/// Looks up a provider model with a single-user-message estimator by its exact ID.
#[inline]
pub fn request_model(model: &str) -> Option<&'static RequestModel<'static>> {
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

/// Looks up the single-user-message estimator shared by models with the same tokenizer.
/// Its totals include the training model's framing, which can differ from the requested model's.
/// For a model-specific total, use [`request_model`] and [`RequestModel::try_estimate_bytes`].
#[inline]
pub fn request_estimator(model: &str) -> Option<&'static SingleUserEstimator<'static>> {
    request_model(model).map(|model| &model.estimator)
}

/// Estimated input tokens of a whole [`Request`], from [`Model::estimate_request`].
#[derive(Clone, Copy, Debug, Default, Eq, Hash, PartialEq)]
pub struct RequestEstimate {
    /// Tokens by kind. Mistral counts role controls as overhead instead of text.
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
    /// Resolve a provider request without changing strict model lookup. An
    /// unknown ID can still use the bundled raw-text policy and its own frame.
    pub fn resolve_request(id: &str, resolve: impl FnOnce(&str) -> Result<Self>) -> Result<Self> {
        match resolve(id) {
            Err(crate::Error::UnknownModel { .. }) => {
                let (weights, _) = crate::text_estimator(id)?;
                let spec = crate::ModelSpec::text(weights.name()).expect("valid tokenizer ID");
                let mut model = Self::from_spec(id, &spec)?;
                model.request_frame = crate::RequestFrame::for_model(id);
                Ok(model)
            }
            result => result,
        }
    }

    /// Local role and tool formatting for the resolved raw-text model.
    pub fn request_frame(&self) -> crate::RequestFrame {
        self.request_frame
    }

    /// Estimates the input tokens of a whole request.
    ///
    /// [`Request::raw_texts`] are counted independently with no framing. Models with only
    /// a request fit use substitute raw weights for these batches, as in [`crate::estimate_text`].
    /// Missing weights use the same fallback policy for conversations. An
    /// explicit registry exclusion still prevents text estimation.
    ///
    /// For conversations, a [`single_user`](Self::single_user) estimator scores the texts together,
    /// and adds the model's own [`RequestModel::framing`]. Any other model counts each text with its
    /// tokenizer and applies its [`crate::RequestFrame`], defaulting to [`Request::framing`].
    ///
    /// Returns [`crate::Error::Estimate`] if the input exceeds `i32::MAX` bytes per
    /// independent text or in total for texts scored together.
    pub fn estimate_request(&self, request: impl Request) -> Result<RequestEstimate> {
        self.estimate_request_with_frame(request, self.request_frame)
    }

    // A snapshot's assignment is authoritative, even when the bundled
    // catalog has a fit for the same ID. Never replace its media or framing.
    fn request_raw_spec(&self) -> Option<crate::Spec<'_>> {
        if self.text_disabled {
            return None;
        }
        if let Some(spec) = self.raw_spec() {
            return Some(spec);
        }
        #[cfg(feature = "snapshot")]
        if let Some(binding) = &self.binding {
            return binding.substitute().map(|weights| *weights.model);
        }
        // A custom alias can shadow an unrelated bundled raw tokenizer.
        if self.request_model().is_some() {
            return crate::fallback_text_estimator(None).map(|(weights, _)| *weights.model);
        }
        crate::text_estimator(self.id())
            .ok()
            .map(|(weights, _)| *weights.model)
    }

    /// Estimate with the caller's resolved catalog frame. Joint fits retain
    /// their own calibrated training and target framing.
    pub fn estimate_request_with_frame(
        &self,
        request: impl Request,
        frame: crate::RequestFrame,
    ) -> Result<RequestEstimate> {
        if let Some(texts) = request.raw_texts() {
            let spec = self
                .request_raw_spec()
                .ok_or_else(|| self.missing_estimator())?;
            let text = sum_texts(texts, |text| Ok(spec.try_estimate_bytes(text.as_bytes())?))?;
            return Ok(RequestEstimate {
                tokens: TokenBreakdown {
                    text,
                    ..TokenBreakdown::default()
                },
                calibrated: false,
            });
        }
        match self.request_model() {
            Some(model) => self.estimate_joint(&model, request, frame),
            None => Ok(RequestEstimate {
                tokens: self.count_with_spec(frame.flatten(request), self.request_raw_spec())?,
                calibrated: false,
            }),
        }
    }

    fn estimate_joint(
        &self,
        model: &RequestModel,
        request: impl Request,
        frame: crate::RequestFrame,
    ) -> Result<RequestEstimate> {
        let mut joint = model.estimator.joint();
        let shape = Shape::collect(&request, frame, |text| joint.try_add(text))?;

        let eligible = request.calibration_eligible();
        let total = joint.total();
        let framing = self.custom_framing().unwrap_or(model.framing);
        let reframed = model.reframe_as(framing, total, &shape.framed);
        let text = total.saturating_sub(joint.framing()).min(reframed);
        let mut tokens = TokenBreakdown {
            text,
            overhead: reframed - text,
            ..TokenBreakdown::default()
        };
        self.add_media(&frame.flatten(request), &mut tokens)?;
        Ok(RequestEstimate {
            tokens,
            calibrated: self.custom_framing().is_none()
                && self.id() == model.estimator.id.as_str()
                && model.matches_training()
                && shape.is_single_user_text()
                && eligible,
        })
    }
}

/// What a request contains, to compare with what an estimator was trained on.
#[derive(Default)]
struct Shape {
    framed: FramedItems,
    texts: usize,
    other: bool,
}

impl Shape {
    fn collect(
        request: &impl Request,
        frame: crate::RequestFrame,
        mut add: impl FnMut(&str) -> Result<(), EstimateError>,
    ) -> Result<Self> {
        let mut shape = Self::default();
        let mut result = Ok(());
        request.visit_framed(frame, true, &mut |item| {
            if result.is_err() {
                return;
            }
            shape.see(item);
            let text = match item {
                Item::Part(ContentPart::Text(text))
                | Item::Tool(text)
                | Item::FunctionField { text, .. } => text,
                Item::Message {
                    name: Some(name), ..
                } => name,
                _ => return,
            };
            result = add(text);
        });
        result?;
        Ok(shape)
    }

    fn see(&mut self, item: Item<'_>) {
        self.framed.see(item);
        match item {
            Item::Message {
                role: "user",
                name: None,
            } => {}
            Item::Part(ContentPart::Text(text)) if !text.is_empty() => self.texts += 1,
            _ => self.other = true,
        }
    }

    fn is_single_user_text(&self) -> bool {
        self.framed.messages == 1 && self.texts == 1 && !self.other
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{binding, Error, Message, Messages, RequestFrame};

    // Simulate the estimator's byte limit without allocating multi-gigabyte texts.
    #[test]
    fn raw_texts_apply_the_limit_independently_and_keep_the_first_error() {
        let count = |text: &str| {
            if text.len() > 2 {
                return Err(EstimateError::TextTooLong.into());
            }
            Ok(1)
        };
        assert_eq!(sum_texts(["é", "é"], count), Ok(2));
        assert_eq!(
            sum_texts(["é", "éx", "x"], count),
            Err(Error::Estimate(EstimateError::TextTooLong))
        );
    }

    #[test]
    fn joint_limit_includes_names_and_stops_scoring_after_overflow() {
        let request = Messages {
            messages: &[Message {
                role: "user",
                name: Some("é"),
                content: "x",
            }; 2],
            framing: Framing::OPENAI,
        };
        let mut bytes = 0;
        let result = Shape::collect(&request, RequestFrame::default(), |text| {
            bytes += text.len();
            if bytes > 2 {
                return Err(EstimateError::TextTooLong);
            }
            Ok(())
        });
        assert_eq!(bytes, 3);
        let error = result.err().unwrap();
        assert_eq!(error, Error::Estimate(EstimateError::TextTooLong));
        assert_eq!(error.to_string(), binding::messages::TEXT_TOO_LONG);
        assert_eq!(
            binding::Error::from(error).kind(),
            binding::ErrorKind::TextTooLong
        );
    }
}
