//! First-class resolved model handle spanning text, image, audio, and request estimators.

use alloc::string::{String, ToString};
use core::fmt;

#[cfg(feature = "sniff")]
use stopdividingbyfour_core::ImageDetail;
#[cfg(feature = "estimate")]
use stopdividingbyfour_core::SingleUserEstimator;
use stopdividingbyfour_core::{AudioInput, ImageInput};
use stopdividingbyfour_registry::{Modality, ModelId, ModelSpec};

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
    #[cfg(feature = "exact")]
    exact_only: Option<crate::exact::Encoding>,
    image: Option<ImageCounter>,
    audio: Option<AudioCounter>,
    #[cfg(feature = "estimate")]
    request: Option<&'static RequestModel>,
    #[cfg(feature = "estimate")]
    custom_framing: Option<Framing>,
}

/// Keeps store failures distinct from unsupported or unknown models.
#[derive(Debug, thiserror::Error)]
pub enum ResolveError<E> {
    /// A lookup layer failed. No fallback was attempted.
    #[error("registry lookup failed: {0}")]
    Lookup(E),
    /// The requested model or one of its counters is unavailable.
    #[error(transparent)]
    Bind(#[from] Error),
}

impl From<ResolveError<core::convert::Infallible>> for Error {
    fn from(error: ResolveError<core::convert::Infallible>) -> Self {
        match error {
            ResolveError::Lookup(never) => match never {},
            ResolveError::Bind(error) => error,
        }
    }
}

impl Model {
    /// Resolve across all modalities in the offline catalog.
    pub fn from_id(model: &str) -> Result<Self> {
        Ok(Self::from_registry(model, &BundledCatalog)?)
    }

    /// Resolve a custom model, delegating only misses.
    ///
    /// ```
    /// use stopdividingbyfour_runtime::{BundledCatalog, Model, ModelRegistry, ModelSpec};
    /// let private = |id: &str| -> std::io::Result<Option<ModelSpec>> {
    ///     Ok(if id == "internal/chat" { ModelSpec::text("cl100k_base") } else { None })
    /// };
    /// let registry = private.or(BundledCatalog.map_err(|never| match never {}));
    /// let model = Model::from_registry("internal/chat", &registry)?;
    /// assert_eq!(model.id(), "internal/chat");
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    pub fn from_registry<E>(
        id: &str,
        registry: &(impl crate::ModelRegistry<ModelSpec, E> + ?Sized),
    ) -> Result<Self, ResolveError<E>> {
        let unknown = || Error::UnknownModel {
            name: id.to_string(),
        };
        ModelId::new(id).ok_or_else(unknown)?;
        let spec = registry
            .lookup(id)
            .map_err(ResolveError::Lookup)?
            .ok_or_else(unknown)?;
        Ok(Self::from_spec(id, &spec)?)
    }

    /// Bind an already resolved description without consulting any fallback.
    pub fn from_spec(id: &str, spec: &ModelSpec) -> Result<Self> {
        let unknown = || Error::UnknownModel {
            name: id.to_string(),
        };
        ModelId::new(id).ok_or_else(unknown)?;
        let text: Result<Option<TextTokenizer>> = spec
            .tokenizer()
            .map(|name| {
                let tokenizer = TextTokenizer::from_name(name)?;
                #[cfg(feature = "estimate")]
                if !spec.accepts_estimator(tokenizer.estimator().as_str()) {
                    return Err(Error::UnsupportedTokenizer {
                        model: id.to_string(),
                        tokenizer: name.to_string(),
                    });
                }
                Ok(tokenizer)
            })
            .transpose();
        #[cfg(feature = "exact")]
        let exact_only = crate::model::ENCODERS
            .iter()
            .find(|(name, _)| {
                text.is_err() && spec.allows_exact() && spec.tokenizer() == Some(*name)
            })
            .map(|(_, encoding)| *encoding);
        #[cfg(feature = "exact")]
        let text = if exact_only.is_some() { None } else { text? };
        #[cfg(not(feature = "exact"))]
        let text = text?;
        #[cfg(feature = "exact")]
        let text = text.map(|mut tokenizer| {
            if !spec.allows_exact() {
                tokenizer.exact = None;
            }
            tokenizer
        });
        #[cfg(feature = "estimate")]
        let request = spec
            .base()
            .map(|base| {
                let request = request_model(base).ok_or_else(unknown)?;
                let tokenizer =
                    crate::ModelResolver::<crate::Text>::resolve(&BundledCatalog, request.id)
                        .ok_or_else(unknown)?;
                if !spec.accepts_estimator(tokenizer.as_str()) {
                    return Err(Error::UnsupportedTokenizer {
                        model: id.to_string(),
                        tokenizer: tokenizer.to_string(),
                    });
                }
                Ok(request)
            })
            .transpose()?;
        #[cfg(not(feature = "estimate"))]
        if spec.base().is_some() {
            return Err(unknown());
        }
        if spec.tokenizer().is_none()
            && spec.base().is_none()
            && spec.image().is_none()
            && spec.audio().is_none()
        {
            return Err(unknown());
        }
        Ok(Self {
            id: id.to_string(),
            text,
            #[cfg(feature = "exact")]
            exact_only,
            image: spec.image().map(ImageCounter::from_name).transpose()?,
            audio: spec.audio().map(AudioCounter::from_name).transpose()?,
            #[cfg(feature = "estimate")]
            request,
            #[cfg(feature = "estimate")]
            custom_framing: spec.framing(),
        })
    }

    /// A handle for a custom model. It inherits the base's explicitly assigned media.
    #[cfg(feature = "estimate")]
    pub fn from_custom(model: &CustomModel) -> Result<Self> {
        Self::from_spec(model.id(), &model.spec()?)
    }

    /// Estimate one message using this handle's effective request framing.
    #[cfg(feature = "estimate")]
    pub fn estimate_single_user(&self, text: &[u8]) -> crate::binding::Result<usize> {
        let request = self
            .request
            .ok_or_else(|| crate::binding::Error::UnknownModel(self.id.clone()))?;
        let tokens = request.estimator.try_estimate_bytes(text)?;
        Ok(request.reframe_as(
            self.custom_framing().unwrap_or(request.framing),
            tokens,
            &crate::FramedItems::default(),
        ))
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
            Modality::Text => {
                #[cfg(feature = "exact")]
                if self.exact_only.is_some() {
                    return true;
                }
                self.text.is_some()
            }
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
            if let Some(encoding) = self.exact_only {
                use crate::exact::ExactEncoder;
                breakdown.text += encoding.encode(text).len();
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
