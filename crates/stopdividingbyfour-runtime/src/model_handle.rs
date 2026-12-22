//! First-class resolved model handle spanning text, image, audio, and request estimators.

use alloc::string::{String, ToString};
use core::fmt;

#[cfg(feature = "sniff")]
use stopdividingbyfour_core::ImageDetail;
#[cfg(feature = "estimate")]
use stopdividingbyfour_core::SingleUserEstimator;
use stopdividingbyfour_core::{AudioInput, ImageInput};
use stopdividingbyfour_registry::{Modality, ModelId, ModelResolver, Text};

#[cfg(any(feature = "estimate", feature = "exact"))]
use crate::Countable;
#[cfg(feature = "estimate")]
use crate::{request_model, CustomModel, Framing, RequestModel};
use crate::{AudioCounter, BundledCatalog, Error, ImageCounter, Result, TextTokenizer};

/// Per-modality token counts produced by [`Model::count_estimate`] or [`Model::count_exact`].
#[derive(Clone, Copy, Debug, Default, Eq, Hash, PartialEq)]
pub struct TokenBreakdown {
    /// Tokens from text parts.
    pub text: usize,
    /// Tokens from image parts.
    pub image: usize,
    /// Tokens from audio parts.
    pub audio: usize,
    /// Fixed framing or message overhead.
    pub overhead: usize,
}

impl TokenBreakdown {
    /// Sum of all modalities plus overhead.
    #[inline]
    pub const fn total(self) -> usize {
        self.text + self.image + self.audio + self.overhead
    }
}

/// A resolved model bundling its per-modality counters (`text`, `image`, `audio`) and optional
/// single-user request estimator.
#[derive(Clone, Debug)]
pub struct Model {
    id: String,
    text: Option<TextTokenizer>,
    image: Option<ImageCounter>,
    audio: Option<AudioCounter>,
    #[cfg(feature = "estimate")]
    request: Option<&'static RequestModel>,
    #[cfg(feature = "estimate")]
    custom_framing: Option<Framing>,
}

impl Model {
    /// Resolves a provider or checkpoint model ID across every modality in [`BundledCatalog`].
    ///
    /// Returns [`Error::UnknownModel`] only when no modality recognizes `model`.
    pub fn from_id(model: &str) -> Result<Self> {
        let Some(model_id) = ModelId::new(model) else {
            return Err(Error::UnknownModel {
                name: model.to_string(),
            });
        };

        let text_known = ModelResolver::<Text>::resolve(&BundledCatalog, model_id).is_some();
        let text = TextTokenizer::from_model(model).ok();
        let image = ImageCounter::from_model(model).ok();
        let audio = AudioCounter::from_model(model).ok();
        #[cfg(feature = "estimate")]
        let request = request_model(model);
        #[cfg(not(feature = "estimate"))]
        let request_known = false;
        #[cfg(feature = "estimate")]
        let request_known = request.is_some();

        if !text_known && image.is_none() && audio.is_none() && !request_known {
            return Err(Error::UnknownModel {
                name: model.to_string(),
            });
        }

        Ok(Self {
            id: model.to_string(),
            text,
            image,
            audio,
            #[cfg(feature = "estimate")]
            request,
            #[cfg(feature = "estimate")]
            custom_framing: None,
        })
    }

    /// Resolve a model using caller-supplied layers. A registry can return any
    /// compiled model under a private deployment ID.
    ///
    /// ```
    /// use stopdividingbyfour_runtime::{BundledCatalog, Model, ModelRegistry};
    /// let aliases = |id: &str| match id {
    ///     "internal/chat" => BundledCatalog.lookup("gpt-4o"),
    ///     _ => Ok(None),
    /// };
    /// let registry = aliases.or(BundledCatalog);
    /// let model = Model::from_registry("internal/chat", &registry)?;
    /// assert_eq!(model.id(), "internal/chat");
    /// # Ok::<(), stopdividingbyfour_runtime::Error>(())
    /// ```
    pub fn from_registry(
        id: &str,
        registry: &impl crate::ModelRegistry<Self, Error>,
    ) -> Result<Self> {
        let unknown = || Error::UnknownModel {
            name: id.to_string(),
        };
        ModelId::new(id).ok_or_else(unknown)?;
        let mut model = registry.lookup(id)?.ok_or_else(unknown)?;
        if model.id != id {
            model.id = id.to_string();
        }
        Ok(model)
    }

    /// A handle for a custom model. It counts text, images and audio as the base model does.
    #[cfg(feature = "estimate")]
    pub fn from_custom(model: &CustomModel) -> Result<Self> {
        Ok(Self {
            id: model.id().to_string(),
            custom_framing: Some(model.framing),
            ..Self::from_id(model.base().id.as_str())?
        })
    }

    #[cfg(feature = "estimate")]
    pub(crate) fn custom_framing(&self) -> Option<&Framing> {
        self.custom_framing.as_ref()
    }

    /// The model identifier this handle was resolved from.
    #[inline]
    pub fn id(&self) -> &str {
        &self.id
    }

    /// The compiled-in text tokenizer for this model, if available.
    #[inline]
    pub fn text(&self) -> Option<TextTokenizer> {
        self.text
    }

    /// The image token counter for this model, if it supports image inputs.
    #[inline]
    pub fn image(&self) -> Option<ImageCounter> {
        self.image
    }

    /// The audio token counter for this model, if it supports audio inputs.
    #[inline]
    pub fn audio(&self) -> Option<AudioCounter> {
        self.audio
    }

    /// The single-user-message request estimator for this model, if any. Its
    /// [`id`](SingleUserEstimator::id) is the model it was trained on.
    #[cfg(feature = "estimate")]
    #[inline]
    pub fn single_user(&self) -> Option<&'static SingleUserEstimator<'static>> {
        self.request.map(|model| model.estimator)
    }

    /// The request estimator and framing for this model, if any. For a custom model, those of its
    /// base.
    #[cfg(feature = "estimate")]
    #[inline]
    pub fn request_model(&self) -> Option<&'static RequestModel> {
        self.request
    }

    /// Whether this model has a counter available for `modality`.
    #[inline]
    pub fn supports(&self, modality: Modality) -> bool {
        match modality {
            Modality::Text => self.text.is_some(),
            Modality::Image => self.image.is_some(),
            Modality::Audio => self.audio.is_some(),
        }
    }

    /// Counts tokens for one image input, or returns [`Error::UnsupportedModality`] if this model
    /// has no image counter.
    #[inline]
    pub fn count_image(&self, input: ImageInput) -> Result<usize> {
        let counter = self.image.ok_or_else(|| Error::UnsupportedModality {
            model: self.id.clone(),
            modality: Modality::Image,
        })?;
        Ok(counter.count(input))
    }

    /// Sniffs dimensions from image header bytes and counts tokens.
    #[cfg(feature = "sniff")]
    #[inline]
    pub fn count_image_bytes(&self, bytes: &[u8], detail: ImageDetail) -> Result<usize> {
        let counter = self.image.ok_or_else(|| Error::UnsupportedModality {
            model: self.id.clone(),
            modality: Modality::Image,
        })?;
        counter.count_bytes(bytes, detail)
    }

    /// Counts tokens for one audio input, or returns [`Error::UnsupportedModality`] if this model
    /// has no audio counter.
    #[inline]
    pub fn count_audio(&self, input: AudioInput) -> Result<usize> {
        let counter = self.audio.ok_or_else(|| Error::UnsupportedModality {
            model: self.id.clone(),
            modality: Modality::Audio,
        })?;
        Ok(counter.count(input))
    }

    /// Estimates tokens across all modalities present in `input`.
    #[cfg(feature = "estimate")]
    pub fn count_estimate(&self, input: impl Countable) -> Result<TokenBreakdown> {
        let mut breakdown = TokenBreakdown {
            overhead: input.overhead(),
            ..TokenBreakdown::default()
        };
        let mut err: Option<Error> = None;

        input.texts(&mut |text| {
            if err.is_some() {
                return;
            }
            match self.text {
                Some(tok) => breakdown.text += tok.count_estimate_bytes(text.as_bytes()),
                None => {
                    err = Some(Error::UnsupportedModality {
                        model: self.id.clone(),
                        modality: Modality::Text,
                    });
                }
            }
        });
        if let Some(e) = err {
            return Err(e);
        }

        self.add_media(&input, &mut breakdown)?;
        Ok(breakdown)
    }

    /// Counts exact text tokens plus analytical media tokens across all modalities in `input`.
    #[cfg(feature = "exact")]
    pub fn count_exact(&self, input: impl Countable) -> Result<TokenBreakdown> {
        let mut breakdown = TokenBreakdown {
            overhead: input.overhead(),
            ..TokenBreakdown::default()
        };
        let mut err: Option<Error> = None;

        input.texts(&mut |text| {
            if err.is_some() {
                return;
            }
            match self.text {
                Some(tok) => match tok.count_exact(text) {
                    Ok(tokens) => breakdown.text += tokens,
                    Err(e) => err = Some(e),
                },
                None => {
                    err = Some(Error::UnsupportedModality {
                        model: self.id.clone(),
                        modality: Modality::Text,
                    });
                }
            }
        });
        if let Some(e) = err {
            return Err(e);
        }

        self.add_media(&input, &mut breakdown)?;
        Ok(breakdown)
    }

    /// Adds the image and audio tokens of `input`.
    #[cfg(any(feature = "estimate", feature = "exact"))]
    pub(crate) fn add_media(
        &self,
        input: &impl Countable,
        tokens: &mut TokenBreakdown,
    ) -> Result<()> {
        let mut err: Option<Error> = None;

        input.images(&mut |img| {
            if err.is_some() {
                return;
            }
            match self.image {
                Some(counter) => {
                    tokens.image = tokens.image.saturating_add(counter.count(img));
                }
                None => {
                    err = Some(Error::UnsupportedModality {
                        model: self.id.clone(),
                        modality: Modality::Image,
                    });
                }
            }
        });
        if let Some(e) = err {
            return Err(e);
        }

        input.audio(&mut |aud| {
            if err.is_some() {
                return;
            }
            match self.audio {
                Some(counter) => {
                    tokens.audio = tokens.audio.saturating_add(counter.count(aud));
                }
                None => {
                    err = Some(Error::UnsupportedModality {
                        model: self.id.clone(),
                        modality: Modality::Audio,
                    });
                }
            }
        });
        err.map_or(Ok(()), Err)
    }
}

impl fmt::Display for Model {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.id)
    }
}
