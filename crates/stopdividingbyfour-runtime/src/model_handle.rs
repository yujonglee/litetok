//! First-class resolved model handle spanning text, image, audio, video, and request estimators.

use alloc::string::{String, ToString};
use core::fmt;

#[cfg(feature = "sniff")]
use stopdividingbyfour_core::ImageDetail;
#[cfg(feature = "estimate")]
use stopdividingbyfour_core::SingleUserEstimator;
use stopdividingbyfour_core::{AudioInput, ImageInput, VideoInput};
use stopdividingbyfour_registry::{Modality, ModelId, ModelSpec};

#[cfg(any(feature = "estimate", feature = "exact"))]
use crate::Countable;
#[cfg(feature = "estimate")]
use crate::{request_model, CustomModel, Framing, RequestModel};
use crate::{
    AudioCounter, BundledCatalog, Error, ImageCounter, Result, TextTokenizer, VideoCounter,
};

/// Per-modality token counts produced by [`Model::count_estimate`] or [`Model::count_exact`].
#[derive(Clone, Copy, Debug, Default, Eq, Hash, PartialEq)]
pub struct TokenBreakdown {
    /// Tokens from text parts.
    pub text: usize,
    /// Tokens from image parts.
    pub image: usize,
    /// Tokens from audio parts.
    pub audio: usize,
    /// Video frames, any modeled timestamps and the selected soundtrack.
    pub video: usize,
    /// Fixed framing or message overhead.
    pub overhead: usize,
}

impl TokenBreakdown {
    /// Sum of all modalities plus overhead.
    #[inline]
    pub const fn total(self) -> usize {
        self.text
            .saturating_add(self.image)
            .saturating_add(self.audio)
            .saturating_add(self.video)
            .saturating_add(self.overhead)
    }
}

/// A resolved model bundling its per-modality counters (`text`, `image`, `audio`, `video`) and optional
/// single-user request estimator.
#[derive(Clone, Debug)]
pub struct Model {
    id: String,
    text: Option<TextTokenizer>,
    #[cfg(feature = "exact")]
    exact_only: Option<crate::exact::Encoding>,
    image: Option<ImageCounter>,
    audio: Option<AudioCounter>,
    video: Option<VideoCounter>,
    #[cfg(feature = "estimate")]
    request: Option<&'static RequestModel<'static>>,
    #[cfg(feature = "snapshot")]
    pub(crate) binding: Option<alloc::boxed::Box<crate::snapshot::Binding>>,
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
    #[cfg(feature = "snapshot")]
    pub(crate) fn from_binding(id: &str, binding: crate::snapshot::Binding) -> Self {
        #[cfg(feature = "exact")]
        let exact_only = match &binding.exact {
            crate::snapshot::Exact::BuiltIn { encoding } => crate::model::ENCODERS
                .iter()
                .find(|(name, _)| *name == encoding)
                .map(|(_, encoder)| *encoder),
            _ => None,
        };
        Self {
            id: id.to_string(),
            binding: Some(alloc::boxed::Box::new(binding)),
            text: None,
            request: None,
            custom_framing: None,
            image: None,
            audio: None,
            // A v1 snapshot cannot assign video. Keep this handle generation-local.
            video: None,
            #[cfg(feature = "exact")]
            exact_only,
        }
    }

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
            && spec.video().is_none()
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
            video: spec.video().map(VideoCounter::from_name).transpose()?,
            #[cfg(feature = "estimate")]
            request,
            #[cfg(feature = "estimate")]
            custom_framing: spec.framing(),
            #[cfg(feature = "snapshot")]
            binding: None,
        })
    }

    /// A handle for a custom model. It inherits the base's explicitly assigned media.
    #[cfg(feature = "estimate")]
    pub fn from_custom(model: &CustomModel) -> Result<Self> {
        if !model.framing.is_valid() {
            return Err(Error::UnknownModel {
                name: model.id().into(),
            });
        }
        let mut resolved = model.base.clone();
        resolved.id = model.id().into();
        resolved.custom_framing = Some(model.framing);
        #[cfg(feature = "snapshot")]
        if let Some(binding) = &mut resolved.binding {
            binding.provider = None;
        }
        Ok(resolved)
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

    /// Compiled-in image counter. Use `image_formula` for either catalog.
    #[inline]
    pub fn image(&self) -> Option<ImageCounter> {
        self.image
    }

    /// Compiled-in audio counter. Use `audio_formula` for either catalog.
    #[inline]
    pub fn audio(&self) -> Option<AudioCounter> {
        self.audio
    }

    /// Compiled-in video counter. Available for bundled and explicitly assigned specs.
    #[inline]
    pub fn video(&self) -> Option<VideoCounter> {
        self.video
    }

    /// The single-user-message request estimator for this model, if any. Its
    /// [`id`](SingleUserEstimator::id) is the model it was trained on.
    #[cfg(feature = "estimate")]
    #[inline]
    pub fn single_user(&self) -> Option<SingleUserEstimator<'_>> {
        self.request_model().map(|model| model.estimator)
    }

    /// The request estimator and framing for this model, if any. For a custom model, those of its
    /// base.
    #[cfg(feature = "estimate")]
    #[inline]
    pub fn request_model(&self) -> Option<RequestModel<'_>> {
        #[cfg(feature = "snapshot")]
        if let Some(binding) = &self.binding {
            return binding.request(&self.id);
        }
        self.request.copied()
    }

    /// The raw estimator bound to this handle, including downloaded weights.
    #[cfg(feature = "estimate")]
    pub fn raw_spec(&self) -> Option<crate::Spec<'_>> {
        #[cfg(feature = "snapshot")]
        if let Some(binding) = &self.binding {
            return binding.raw();
        }
        self.text.map(|t| *t.model)
    }

    /// Return the raw fit or explain why it cannot be used.
    #[cfg(feature = "estimate")]
    pub fn require_raw_spec(&self) -> Result<crate::Spec<'_>> {
        self.raw_spec().ok_or_else(|| self.missing_estimator())
    }

    #[cfg(feature = "estimate")]
    fn missing_estimator(&self) -> Error {
        #[cfg(feature = "snapshot")]
        if self.estimation_disabled() {
            return Error::EstimationDisabled {
                model: self.id.clone(),
            };
        }
        Error::UnsupportedModality {
            model: self.id.clone(),
            modality: Modality::Text,
        }
    }

    pub fn image_formula(&self) -> Option<crate::ImageFormula> {
        #[cfg(feature = "snapshot")]
        if let Some(binding) = &self.binding {
            return binding.image;
        }
        self.image.map(ImageCounter::formula)
    }

    pub fn audio_formula(&self) -> Option<crate::AudioFormula> {
        #[cfg(feature = "snapshot")]
        if let Some(binding) = &self.binding {
            return binding.audio;
        }
        self.audio.map(AudioCounter::formula)
    }

    /// Video processing rule, if assigned.
    pub fn video_formula(&self) -> Option<crate::VideoFormula> {
        self.video.map(VideoCounter::formula)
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
                #[cfg(feature = "snapshot")]
                if self.raw_spec().is_some() {
                    return true;
                }
                self.text.is_some()
            }
            Modality::Image => self.image_formula().is_some(),
            Modality::Audio => self.audio_formula().is_some(),
            Modality::Video => self.video_formula().is_some(),
        }
    }

    /// Counts tokens for one image input, or returns [`Error::UnsupportedModality`] if this model
    /// has no image counter.
    #[inline]
    pub fn count_image(&self, input: ImageInput) -> Result<usize> {
        let counter = self
            .image_formula()
            .ok_or_else(|| Error::UnsupportedModality {
                model: self.id.clone(),
                modality: Modality::Image,
            })?;
        Ok(crate::count_image_formula(counter, input))
    }

    /// Sniffs dimensions from image header bytes and counts tokens.
    #[cfg(feature = "sniff")]
    #[inline]
    pub fn count_image_bytes(&self, bytes: &[u8], detail: ImageDetail) -> Result<usize> {
        let counter = self
            .image_formula()
            .ok_or_else(|| Error::UnsupportedModality {
                model: self.id.clone(),
                modality: Modality::Image,
            })?;
        {
            let dimensions = crate::image_dimensions(bytes)?;
            Ok(crate::count_image_formula(
                counter,
                ImageInput {
                    width: dimensions.width,
                    height: dimensions.height,
                    detail,
                },
            ))
        }
    }

    /// Counts tokens for one audio input, or returns [`Error::UnsupportedModality`] if this model
    /// has no audio counter.
    #[inline]
    pub fn count_audio(&self, input: AudioInput) -> Result<usize> {
        let counter = self
            .audio_formula()
            .ok_or_else(|| Error::UnsupportedModality {
                model: self.id.clone(),
                modality: Modality::Audio,
            })?;
        Ok(crate::count_audio_formula(counter, input))
    }

    /// Estimates tokens for one video input, or returns [`Error::UnsupportedModality`] if this model
    /// has no video counter.
    #[inline]
    pub fn count_video(&self, input: VideoInput) -> Result<usize> {
        let counter = self
            .video_formula()
            .ok_or_else(|| Error::UnsupportedModality {
                model: self.id.clone(),
                modality: Modality::Video,
            })?;
        crate::count_video_formula(counter, input).map_err(Into::into)
    }

    /// Estimates tokens across all modalities present in `input`.
    ///
    /// # Panics
    ///
    /// If a text is longer than `i32::MAX` bytes.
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
            match self.require_raw_spec() {
                Ok(tok) => {
                    breakdown.text = breakdown
                        .text
                        .saturating_add(tok.estimate_bytes(text.as_bytes()))
                }
                Err(error) => err = Some(error),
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

    /// Adds the image, audio and video tokens of `input`.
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
            match self.image_formula() {
                Some(counter) => {
                    tokens.image = tokens
                        .image
                        .saturating_add(crate::count_image_formula(counter, img));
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
            match self.audio_formula() {
                Some(counter) => {
                    tokens.audio = tokens
                        .audio
                        .saturating_add(crate::count_audio_formula(counter, aud));
                }
                None => {
                    err = Some(Error::UnsupportedModality {
                        model: self.id.clone(),
                        modality: Modality::Audio,
                    });
                }
            }
        });
        if let Some(e) = err {
            return Err(e);
        }
        input.video(&mut |video| {
            if err.is_none() {
                match self.count_video(video) {
                    Ok(count) => tokens.video = tokens.video.saturating_add(count),
                    Err(e) => err = Some(e),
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
