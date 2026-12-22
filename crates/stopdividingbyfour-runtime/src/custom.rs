use alloc::string::{String, ToString};

use crate::{request_model, EstimateError, FramedItems, Framing, ModelId, RequestModel};

/// A model that is not built in, or a correction to one that is.
///
/// ```
/// # use stopdividingbyfour_runtime::CustomModel;
/// let mut model = CustomModel::new("claude-next", "claude-sonnet-5-5")?;
/// model.framing.tools.present = 310;
/// # Ok::<(), stopdividingbyfour_runtime::CustomModelError>(())
/// ```
#[derive(Clone, Debug)]
pub struct CustomModel {
    id: String,
    base: &'static RequestModel,
    /// The fixed tokens the model adds around a request. Starts as the base model's.
    pub framing: Framing,
}

/// Why a [`CustomModel`] cannot be used.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum CustomModelError {
    /// The ID is empty or has whitespace or control characters.
    #[error("invalid custom model ID {id:?}")]
    InvalidId {
        /// The ID given.
        id: String,
    },
    /// The base is not one of [`request_models`](crate::request_models).
    #[error("{base:?} is not a built-in model that custom model {id:?} can use as its base")]
    UnknownBase {
        /// The custom model's ID.
        id: String,
        /// The base given.
        base: String,
    },
    /// A framing value is above [`CustomModel::MAX_FRAMING`].
    #[error(
        "framing values of custom model {id:?} must be at most {}",
        CustomModel::MAX_FRAMING
    )]
    FramingTooLarge {
        /// The custom model's ID.
        id: String,
    },
    /// Two custom models have the same ID.
    #[error("custom model {id:?} is defined twice")]
    Duplicate {
        /// The ID both have.
        id: String,
    },
}

impl CustomModel {
    /// The largest value of each field of [`framing`](Self::framing).
    pub const MAX_FRAMING: usize = 65_535;

    /// Defines the model `id`, which counts text and images as `base` does. `base` is one of
    /// [`request_models`](crate::request_models). To correct a built-in model, pass its ID twice.
    pub fn new(id: &str, base: &str) -> Result<Self, CustomModelError> {
        if ModelId::new(id).is_none() {
            return Err(CustomModelError::InvalidId { id: id.to_string() });
        }
        let base = request_model(base).ok_or_else(|| CustomModelError::UnknownBase {
            id: id.to_string(),
            base: base.to_string(),
        })?;
        Ok(Self {
            id: id.to_string(),
            base,
            framing: *base.framing,
        })
    }

    /// This model under another ID.
    pub fn renamed(&self, id: &str) -> Result<Self, CustomModelError> {
        if ModelId::new(id).is_none() {
            return Err(CustomModelError::InvalidId { id: id.to_string() });
        }
        Ok(Self {
            id: id.to_string(),
            ..self.clone()
        })
    }

    /// The model ID.
    pub fn id(&self) -> &str {
        &self.id
    }

    /// The built-in model that supplies the text and image counts.
    pub fn base(&self) -> &'static RequestModel {
        self.base
    }

    /// Checks that no framing value is above [`MAX_FRAMING`](Self::MAX_FRAMING).
    pub fn validate(&self) -> Result<(), CustomModelError> {
        let Framing {
            per_message,
            per_name,
            reply,
            system,
            tools,
        } = self.framing;
        let crate::ToolFraming {
            present,
            present_serial,
            choice_any,
            choice_tool,
            single_call,
            parallel_turn,
            parallel_call,
            per_input,
        } = tools;
        let values = [
            per_message,
            per_name,
            reply,
            system,
            present,
            present_serial,
            choice_any,
            choice_tool,
            single_call,
            parallel_turn,
            parallel_call,
            per_input,
        ];
        if values.into_iter().any(|value| value > Self::MAX_FRAMING) {
            return Err(CustomModelError::FramingTooLarge {
                id: self.id.clone(),
            });
        }
        Ok(())
    }

    /// Estimated input tokens of one nonempty user message, as UTF-8 bytes. Invalid sequences are
    /// counted byte by byte.
    pub fn try_estimate_bytes(&self, text: &[u8]) -> Result<usize, EstimateError> {
        let tokens = self.base.estimator.try_estimate_bytes(text)?;
        let message = FramedItems::default();
        Ok(self.base.reframe_as(&self.framing, tokens, &message))
    }
}
