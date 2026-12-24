use alloc::string::{String, ToString};

use crate::{AudioSpecId, EstimatorId, Framing, ImageSpecId, ModelId, TokenizerId, VideoSpecId};

/// A portable selection of approved counters. The registry key supplies the requested ID.
/// Engines bind names to their own validated assignments. A caller cannot attach arbitrary
/// weights, authorize a provider endpoint or claim a checkpoint uses a built-in encoder.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ModelSpec {
    tokenizer: Option<String>,
    request: Option<String>,
    assignment: Assignment,
    framing: Option<Framing>,
    raw_frame: Option<RawFrame>,
    image: Option<String>,
    audio: Option<String>,
    video: Option<String>,
    checkpoint: bool,
}

/// Measured local rendering for a raw tokenizer, independent of hosted API access.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "wire", derive(serde::Deserialize, serde::Serialize))]
#[cfg_attr(
    feature = "wire",
    serde(rename_all = "snake_case", deny_unknown_fields)
)]
pub enum RawFrame {
    /// First user turn of the Mistral role and tool template.
    Mistral(u16),
    /// xAI Chat and Responses, including the model's default system prompt.
    Grok(u16),
    /// Cohere v2 Chat defaults. A leading system message may replace the default prompt.
    Cohere {
        first_user: u16,
        system_user: u16,
        next_user: u16,
        assistant: u16,
        #[cfg_attr(feature = "wire", serde(default))]
        per_image: u16,
        #[cfg_attr(feature = "wire", serde(default))]
        first_image_extra: u16,
        /// Wrapper for a single user turn with compact function schemas.
        #[cfg_attr(feature = "wire", serde(default))]
        tool_user: u16,
        #[cfg_attr(feature = "wire", serde(default))]
        next_tool: u16,
        /// Alternative wrappers measured one setting at a time, on one user turn.
        #[cfg_attr(feature = "wire", serde(default))]
        strict_user: u16,
        #[cfg_attr(feature = "wire", serde(default))]
        thinking_disabled_user: u16,
        #[cfg_attr(feature = "wire", serde(default))]
        json_user: u16,
        #[cfg_attr(feature = "wire", serde(default))]
        document_user: u16,
        #[cfg_attr(feature = "wire", serde(default))]
        next_document: u16,
    },
    /// Anthropic Messages with raw or substitute text weights.
    Anthropic(Framing),
    /// Plain OpenAI conversations with measured role controls.
    OpenAiChat {
        first_user: u16,
        assistant_extra: u16,
        tool_prefix: u16,
        expanded_properties: bool,
    },
    /// Entire wrapper around a single OpenAI user text.
    OpenAi(u16),
}

impl RawFrame {
    pub fn is_valid(self) -> bool {
        match self {
            Self::Anthropic(frame) => frame.is_valid(),
            Self::Cohere {
                first_user,
                system_user,
                next_user,
                assistant,
                per_image,
                first_image_extra,
                tool_user,
                next_tool,
                document_user,
                next_document,
                ..
            } => {
                first_user > 0
                    && system_user > 0
                    && next_user > 0
                    && assistant > 0
                    && (first_image_extra == 0 || per_image > 0)
                    && (next_tool == 0 || tool_user > 0)
                    && (next_document == 0 || document_user > 0)
            }
            _ => true,
        }
    }
}

/// Unbound aliases defer to the receiving registry. A resolved assignment
/// constrains binding and can never authorize weights absent from the engine.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Assignment {
    #[default]
    Inherit,
    Disabled,
    Named(String),
}

impl ModelSpec {
    /// Restrict the selection to a particular approved estimator, or disable it.
    #[must_use]
    pub fn with_assignment(mut self, estimator: Option<EstimatorId<'_>>) -> Self {
        self.assignment = match estimator {
            Some(id) => Assignment::Named(id.to_string()),
            None => Assignment::Disabled,
        };
        self
    }

    /// Preserve the distinction between a missing selection and an explicit exclusion.
    pub fn assignment(&self) -> &Assignment {
        &self.assignment
    }

    /// The explicit estimator ID, if the registry has bound one.
    pub fn estimator(&self) -> Option<&str> {
        match &self.assignment {
            Assignment::Named(id) => Some(id),
            _ => None,
        }
    }

    /// Check the receiving engine's own assignment before exposing weights.
    pub fn accepts_estimator(&self, id: &str) -> bool {
        match &self.assignment {
            Assignment::Inherit => true,
            Assignment::Disabled => false,
            Assignment::Named(name) => name == id,
        }
    }

    /// Count with a named raw tokenizer and its approved capabilities.
    pub fn text(tokenizer: &str) -> Option<Self> {
        Some(Self {
            tokenizer: Some(TokenizerId::new(tokenizer)?.to_string()),
            ..Self::default()
        })
    }

    /// Select a request estimator by its base model. Media is opt-in.
    pub fn request(base: &str) -> Option<Self> {
        Some(Self {
            request: Some(ModelId::new(base)?.to_string()),
            ..Self::default()
        })
    }

    /// A checkpoint must use its own tokenizer file for exact counting.
    #[must_use]
    pub fn checkpoint(mut self) -> Self {
        self.checkpoint = true;
        self
    }

    /// Use custom request framing. Overridden requests are uncalibrated.
    pub fn with_framing(mut self, framing: Framing) -> Option<Self> {
        self.request.as_ref()?;
        if !framing.is_valid() {
            return None;
        }
        self.framing = Some(framing);
        Some(self)
    }

    /// Carry a raw tokenizer's measured request format through aliases.
    #[must_use]
    pub fn with_raw_frame(mut self, frame: RawFrame) -> Self {
        self.raw_frame = Some(frame);
        self
    }

    /// Local request format selected for a raw tokenizer.
    pub fn raw_frame(&self) -> Option<RawFrame> {
        self.raw_frame
    }

    /// Select the local Mistral role and tool format without granting API access.
    #[must_use]
    pub fn with_mistral_framing(self, first_user: u16) -> Self {
        self.with_raw_frame(RawFrame::Mistral(first_user))
    }

    /// Measured first-user cost for Mistral-compatible requests.
    pub fn mistral_first_user(&self) -> Option<u16> {
        match self.raw_frame {
            Some(RawFrame::Mistral(cost)) => Some(cost),
            _ => None,
        }
    }

    /// Assign an image formula independently of text.
    #[must_use]
    pub fn with_image(mut self, image: ImageSpecId<'_>) -> Self {
        self.image = Some(image.as_str().into());
        self
    }

    /// Assign an audio formula independently of text.
    #[must_use]
    pub fn with_audio(mut self, audio: AudioSpecId<'_>) -> Self {
        self.audio = Some(audio.as_str().into());
        self
    }

    /// Assign a video formula independently of text.
    #[must_use]
    pub fn with_video(mut self, video: VideoSpecId<'_>) -> Self {
        self.video = Some(video.as_str().into());
        self
    }

    /// Selected raw tokenizer, independent of its estimator.
    pub fn tokenizer(&self) -> Option<&str> {
        self.tokenizer.as_deref()
    }
    /// Provider model supplying the request estimator.
    pub fn base(&self) -> Option<&str> {
        self.request.as_deref()
    }
    /// Optional replacement for the base model's framing.
    pub fn framing(&self) -> Option<Framing> {
        self.framing
    }
    /// Selected image formula.
    pub fn image(&self) -> Option<&str> {
        self.image.as_deref()
    }
    /// Selected audio formula.
    pub fn audio(&self) -> Option<&str> {
        self.audio.as_deref()
    }
    /// Selected video formula.
    pub fn video(&self) -> Option<&str> {
        self.video.as_deref()
    }
    /// Whether the named tokenizer's built-in encoder is eligible.
    pub fn allows_exact(&self) -> bool {
        !self.checkpoint
    }
}
