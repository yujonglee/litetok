/// Text-only countTokens framing. The first turn includes request-wide overhead.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[cfg_attr(feature = "wire", derive(serde::Deserialize, serde::Serialize))]
#[cfg_attr(feature = "wire", serde(deny_unknown_fields))]
pub struct GeminiFraming {
    pub first_user: u16,
    pub first_model: u16,
    pub user_to_user: u16,
    pub user_to_model: u16,
    pub model_to_user: u16,
    pub model_to_model: u16,
    pub system: u16,
}

/// Roles of text turns in a Gemini request.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum GeminiRole {
    User,
    Model,
}

#[cfg(feature = "wire")]
impl<'de> serde::Deserialize<'de> for GeminiRole {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        match String::deserialize(deserializer)?.as_str() {
            "user" => Ok(Self::User),
            "model" => Ok(Self::Model),
            other => Err(serde::de::Error::unknown_variant(other, &["user", "model"])),
        }
    }
}

impl GeminiFraming {
    /// Approximate unmeasured requests with one role token per turn, as in
    /// the measured Gemini Flash templates. System text is counted separately.
    pub const FALLBACK: Self = Self {
        first_user: 1,
        first_model: 1,
        user_to_user: 1,
        user_to_model: 1,
        model_to_user: 1,
        model_to_model: 1,
        system: 0,
    };

    /// Fixed tokens for a nonempty list of turns, excluding all text parts.
    /// A system instruction is separate from the turns and charged once.
    pub fn overhead(
        self,
        roles: impl IntoIterator<Item = GeminiRole>,
        has_system: bool,
    ) -> Option<usize> {
        use GeminiRole::{Model, User};
        let mut roles = roles.into_iter();
        let first = roles.next()?;
        let mut total = usize::from(match first {
            User => self.first_user,
            Model => self.first_model,
        });
        if has_system {
            total += usize::from(self.system);
        }
        let mut previous = first;
        for next in roles {
            let cost = match (previous, next) {
                (User, User) => self.user_to_user,
                (User, Model) => self.user_to_model,
                (Model, User) => self.model_to_user,
                (Model, Model) => self.model_to_model,
            };
            total = total.checked_add(usize::from(cost))?;
            previous = next;
        }
        Some(total)
    }
}

/// Fixed tokens a provider adds around chat messages. The caller picks the values for its model.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "wire", derive(serde::Deserialize, serde::Serialize))]
#[cfg_attr(feature = "wire", serde(deny_unknown_fields))]
#[repr(C)]
pub struct Framing {
    /// Added for every message.
    pub per_message: usize,
    /// Added for every message that has a name.
    pub per_name: usize,
    /// Added once, for the start of the reply.
    pub reply: usize,
    /// Added when the request has a system prompt outside its messages.
    pub system: usize,
    /// Added around tools and tool calls.
    pub tools: ToolFraming,
}

/// Fixed tokens a provider adds for tools. The texts of the tools and calls are not included.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "wire", derive(serde::Deserialize, serde::Serialize))]
#[cfg_attr(feature = "wire", serde(deny_unknown_fields))]
#[repr(C)]
pub struct ToolFraming {
    /// Added once when the request has any tool.
    pub present: usize,
    /// Added in place of [`present`](Self::present) when the model chooses freely whether to call
    /// a tool, but may only make one call at a time.
    pub present_serial: usize,
    /// Added when the model must call some tool.
    pub choice_any: usize,
    /// Added when the model must call one named tool.
    pub choice_tool: usize,
    /// Added for every message with exactly one tool call.
    pub single_call: usize,
    /// Added for every message with several tool calls.
    pub parallel_turn: usize,
    /// Added for every tool call in a message with several.
    pub parallel_call: usize,
    /// Added for every top-level input of a tool call.
    pub per_input: usize,
}

impl Framing {
    /// Maximum supported custom overhead for one field.
    pub const MAX_FIELD: usize = 65_535;

    /// Whether every value fits the custom framing limits.
    pub fn is_valid(&self) -> bool {
        let Framing {
            per_message,
            per_name,
            reply,
            system,
            tools,
        } = *self;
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
        values.into_iter().all(|value| value <= Self::MAX_FIELD)
    }

    /// No framing: only the texts are counted.
    pub const NONE: Self = Self {
        per_message: 0,
        per_name: 0,
        reply: 0,
        system: 0,
        tools: ToolFraming::NONE,
    };
    /// OpenAI chat completions: 3 per message, 1 per name and 3 for the reply. Tokens added for
    /// tools are not measured.
    pub const OPENAI: Self = Self {
        per_message: 3,
        per_name: 1,
        reply: 3,
        ..Self::NONE
    };
}

impl ToolFraming {
    /// Nothing added for tools.
    pub const NONE: Self = Self {
        present: 0,
        present_serial: 0,
        choice_any: 0,
        choice_tool: 0,
        single_call: 0,
        parallel_turn: 0,
        parallel_call: 0,
        per_input: 0,
    };
}

/// Baseline already included in the training labels.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "wire", derive(serde::Deserialize, serde::Serialize))]
pub struct TrainedFrame(pub Framing);

/// Serving parameters applied to a request.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "wire", derive(serde::Deserialize, serde::Serialize))]
pub struct TargetFrame(pub Framing);

impl core::ops::Deref for TargetFrame {
    type Target = Framing;
    fn deref(&self) -> &Framing {
        &self.0
    }
}
