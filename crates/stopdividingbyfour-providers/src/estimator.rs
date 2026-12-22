use serde::de::DeserializeOwned;
use stopdividingbyfour_runtime::{binding, CustomModel, CustomModelError, Model, RequestEstimate};

use crate::definition::{self, FieldCase};
use crate::{
    parse, ChatCompletions, Error, Messages, ProviderRequest, Registry, Responses, Result,
};

/// The request estimates of this crate, with custom models added to the built-in ones.
///
/// ```
/// use stopdividingbyfour_providers::Estimator;
/// use stopdividingbyfour_runtime::CustomModel;
///
/// let mut model = CustomModel::new("claude-next", "claude-sonnet-5-5")?;
/// model.framing.tools.present = 310;
/// let estimator = Estimator::builder().model(model).build()?;
///
/// let body = r#"{"model": "claude-next", "messages": [{"role": "user", "content": "Hi"}]}"#;
/// let estimate = estimator.estimate_messages(body)?;
/// assert!(!estimate.calibrated);
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Clone, Debug, Default)]
pub struct Estimator {
    models: Vec<CustomModel>,
    registry: Option<Registry>,
}

/// Collects the custom models of an [`Estimator`].
#[derive(Clone, Debug, Default)]
pub struct EstimatorBuilder {
    models: Vec<CustomModel>,
    registry: Option<Registry>,
}

impl EstimatorBuilder {
    /// Adds a custom model. It takes precedence over a built-in model with the same ID.
    #[must_use]
    pub fn model(mut self, model: CustomModel) -> Self {
        self.models.push(model);
        self
    }

    /// Adds the models of a registry. They take precedence over built-in models, and models added
    /// with [`model`](Self::model) take precedence over them.
    #[must_use]
    pub fn registry(mut self, registry: Registry) -> Self {
        self.registry = Some(registry);
        self
    }

    /// Fails if a framing value is too large, or if two custom models have the same ID.
    pub fn build(self) -> Result<Estimator, CustomModelError> {
        for (i, model) in self.models.iter().enumerate() {
            model.validate()?;
            if self.models[..i]
                .iter()
                .any(|other| other.id() == model.id())
            {
                return Err(CustomModelError::Duplicate {
                    id: model.id().to_string(),
                });
            }
        }
        Ok(Estimator {
            models: self.models,
            registry: self.registry,
        })
    }
}

impl Estimator {
    /// Starts an estimator with no custom models.
    pub fn builder() -> EstimatorBuilder {
        EstimatorBuilder::default()
    }

    /// Reads the custom models from a JSON array of `{ id, base, framing }`, as the language
    /// bindings take them. A missing `base` is the model `id`, and a missing framing value is the
    /// base's. A base is resolved in the selected generation.
    pub fn from_json(models: &str, case: FieldCase, registry: Option<Registry>) -> Result<Self> {
        let models = definition::parse(models, case, registry.as_ref())?;
        let mut builder = EstimatorBuilder {
            registry,
            ..Self::builder()
        };
        for model in models {
            builder = builder.model(model);
        }
        Ok(builder.build()?)
    }

    /// The version of the [`Registry`] in use, if there is one.
    pub fn registry_version(&self) -> Option<u32> {
        self.registry.as_ref().map(Registry::version)
    }

    /// Estimates the input tokens of an Anthropic Messages body (`POST /v1/messages`).
    pub fn estimate_messages(&self, json: &str) -> Result<RequestEstimate> {
        self.estimate::<Messages>(json)
    }

    /// Estimates the input tokens of an OpenAI Chat Completions body (`POST /v1/chat/completions`).
    pub fn estimate_chat_completions(&self, json: &str) -> Result<RequestEstimate> {
        self.estimate::<ChatCompletions>(json)
    }

    /// Estimates the input tokens of an OpenAI Responses body (`POST /v1/responses`).
    pub fn estimate_responses(&self, json: &str) -> Result<RequestEstimate> {
        self.estimate::<Responses>(json)
    }

    /// Estimates the input tokens of one nonempty user message. Invalid UTF-8 is counted byte by
    /// byte.
    pub fn estimate_single_user(
        &self,
        model: &str,
        text: impl AsRef<[u8]>,
    ) -> binding::Result<usize> {
        self.model(model)
            .map_err(|_| binding::Error::UnknownModel(model.into()))?
            .estimate_single_user(text.as_ref())
    }

    /// Local overrides take precedence. A fetched generation is a complete
    /// replacement, so a removed or disabled assignment cannot reappear.
    pub fn model(&self, id: &str) -> stopdividingbyfour_runtime::Result<Model> {
        if let Some(custom) = self.models.iter().find(|model| model.id() == id) {
            return Model::from_custom(custom);
        }
        match &self.registry {
            Some(registry) => registry
                .model(id)
                .ok_or_else(|| stopdividingbyfour_runtime::Error::UnknownModel { name: id.into() }),
            None => Model::from_id(id),
        }
    }

    /// Estimate raw UTF-8 text with the selected generation.
    pub fn count_estimate(&self, id: &str, text: impl AsRef<[u8]>) -> binding::Result<usize> {
        let model = self.model(id)?;
        let spec = model.raw_spec().ok_or_else(|| {
            stopdividingbyfour_runtime::Error::UnsupportedModality {
                model: id.into(),
                modality: stopdividingbyfour_runtime::Modality::Text,
            }
        })?;
        Ok(spec.try_estimate_bytes(text.as_ref())?)
    }

    fn estimate<T>(&self, json: &str) -> Result<RequestEstimate>
    where
        T: DeserializeOwned + TryInto<ProviderRequest, Error = Error>,
    {
        parse::<T>(json)?.estimate_with(|id| self.model(id))
    }
}
