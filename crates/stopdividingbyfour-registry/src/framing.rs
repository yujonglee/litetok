/// Fixed tokens a provider adds around chat messages. The caller picks the values for its model.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "catalog", derive(serde::Deserialize))]
#[cfg_attr(feature = "catalog", serde(deny_unknown_fields))]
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
#[cfg_attr(feature = "catalog", derive(serde::Deserialize))]
#[cfg_attr(feature = "catalog", serde(deny_unknown_fields))]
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
