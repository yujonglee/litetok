//! Inputs for `TextTokenizer::count_estimate` and `Model::count_estimate`.

use alloc::{string::String, vec::Vec};
#[cfg(feature = "estimate")]
use core::convert::Infallible;

use stopdividingbyfour_core::{AudioInput, ImageInput, VideoInput};
use stopdividingbyfour_registry::{Framing, RawFrame};

/// A token counter for any [`Countable`] input.
pub trait TokenCounter {
    /// Error returned when counting fails. Use [`core::convert::Infallible`] for infallible counters.
    type Error;

    /// Counts the tokens in `input`.
    fn count(&self, input: impl Countable) -> core::result::Result<usize, Self::Error>;
}

impl<T: TokenCounter + ?Sized> TokenCounter for &T {
    type Error = T::Error;

    #[inline]
    fn count(&self, input: impl Countable) -> core::result::Result<usize, Self::Error> {
        (**self).count(input)
    }
}

#[cfg(feature = "estimate")]
impl TokenCounter for crate::TextTokenizer {
    type Error = Infallible;

    #[inline]
    fn count(&self, input: impl Countable) -> core::result::Result<usize, Self::Error> {
        Ok(self.count_estimate(input))
    }
}

/// Something whose tokens can be counted: texts, optional images, audio and video clips, plus a fixed
/// number of framing overhead tokens.
///
/// Each text is counted on its own and the counts are added. Implement it on a request type to
/// count a whole multimodal request in one call without allocating an intermediate list.
pub trait Countable {
    /// Calls `each` with every text part to count.
    fn texts(&self, each: &mut dyn FnMut(&str));

    /// Calls `each` with every image part to count. Defaults to no images.
    #[inline]
    fn images(&self, _each: &mut dyn FnMut(ImageInput)) {}

    /// Calls `each` with every audio part to count. Defaults to no audio.
    #[inline]
    fn audio(&self, _each: &mut dyn FnMut(AudioInput)) {}

    /// Calls `each` with every video part to count. Defaults to no video.
    #[inline]
    fn video(&self, _each: &mut dyn FnMut(VideoInput)) {}

    /// Tokens added on top of the parts, such as chat message framing.
    #[inline]
    fn overhead(&self) -> usize {
        0
    }
}

impl Countable for str {
    #[inline]
    fn texts(&self, each: &mut dyn FnMut(&str)) {
        each(self)
    }
}

impl Countable for String {
    #[inline]
    fn texts(&self, each: &mut dyn FnMut(&str)) {
        each(self)
    }
}

impl Countable for ImageInput {
    #[inline]
    fn texts(&self, _each: &mut dyn FnMut(&str)) {}

    #[inline]
    fn images(&self, each: &mut dyn FnMut(ImageInput)) {
        each(*self)
    }
}

impl Countable for AudioInput {
    #[inline]
    fn texts(&self, _each: &mut dyn FnMut(&str)) {}

    #[inline]
    fn audio(&self, each: &mut dyn FnMut(AudioInput)) {
        each(*self)
    }
}

impl Countable for VideoInput {
    #[inline]
    fn texts(&self, _each: &mut dyn FnMut(&str)) {}

    #[inline]
    fn video(&self, each: &mut dyn FnMut(VideoInput)) {
        each(*self)
    }
}

/// One multimodal content part: text, image, audio or video.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ContentPart<'a> {
    /// A plain text segment.
    Text(&'a str),
    /// An image described by its scalar dimensions and detail level.
    Image(ImageInput),
    /// An audio clip described by its duration.
    Audio(AudioInput),
    /// Statically sampled video, optionally including its soundtrack.
    Video(VideoInput),
}

impl Countable for ContentPart<'_> {
    #[inline]
    fn texts(&self, each: &mut dyn FnMut(&str)) {
        if let Self::Text(text) = *self {
            each(text);
        }
    }

    #[inline]
    fn images(&self, each: &mut dyn FnMut(ImageInput)) {
        if let Self::Image(image) = *self {
            each(image);
        }
    }

    #[inline]
    fn audio(&self, each: &mut dyn FnMut(AudioInput)) {
        if let Self::Audio(audio) = *self {
            each(audio);
        }
    }

    #[inline]
    fn video(&self, each: &mut dyn FnMut(VideoInput)) {
        if let Self::Video(video) = *self {
            each(video);
        }
    }
}

impl<T: Countable + ?Sized> Countable for &T {
    #[inline]
    fn texts(&self, each: &mut dyn FnMut(&str)) {
        (**self).texts(each)
    }

    #[inline]
    fn images(&self, each: &mut dyn FnMut(ImageInput)) {
        (**self).images(each)
    }

    #[inline]
    fn audio(&self, each: &mut dyn FnMut(AudioInput)) {
        (**self).audio(each)
    }

    #[inline]
    fn video(&self, each: &mut dyn FnMut(VideoInput)) {
        (**self).video(each)
    }

    #[inline]
    fn overhead(&self) -> usize {
        (**self).overhead()
    }
}

impl<T: Countable> Countable for [T] {
    #[inline]
    fn texts(&self, each: &mut dyn FnMut(&str)) {
        self.iter().for_each(|item| item.texts(each))
    }

    #[inline]
    fn images(&self, each: &mut dyn FnMut(ImageInput)) {
        self.iter().for_each(|item| item.images(each))
    }

    #[inline]
    fn audio(&self, each: &mut dyn FnMut(AudioInput)) {
        self.iter().for_each(|item| item.audio(each))
    }

    #[inline]
    fn video(&self, each: &mut dyn FnMut(VideoInput)) {
        self.iter().for_each(|item| item.video(each))
    }

    #[inline]
    fn overhead(&self) -> usize {
        self.iter().map(Countable::overhead).sum()
    }
}

impl<T: Countable, const N: usize> Countable for [T; N] {
    #[inline]
    fn texts(&self, each: &mut dyn FnMut(&str)) {
        self.as_slice().texts(each)
    }

    #[inline]
    fn images(&self, each: &mut dyn FnMut(ImageInput)) {
        self.as_slice().images(each)
    }

    #[inline]
    fn audio(&self, each: &mut dyn FnMut(AudioInput)) {
        self.as_slice().audio(each)
    }

    #[inline]
    fn video(&self, each: &mut dyn FnMut(VideoInput)) {
        self.as_slice().video(each)
    }

    #[inline]
    fn overhead(&self) -> usize {
        self.as_slice().overhead()
    }
}

impl<T: Countable> Countable for Vec<T> {
    #[inline]
    fn texts(&self, each: &mut dyn FnMut(&str)) {
        self.as_slice().texts(each)
    }

    #[inline]
    fn images(&self, each: &mut dyn FnMut(ImageInput)) {
        self.as_slice().images(each)
    }

    #[inline]
    fn audio(&self, each: &mut dyn FnMut(AudioInput)) {
        self.as_slice().audio(each)
    }

    #[inline]
    fn video(&self, each: &mut dyn FnMut(VideoInput)) {
        self.as_slice().video(each)
    }

    #[inline]
    fn overhead(&self) -> usize {
        self.as_slice().overhead()
    }
}

/// One chat message. Its role, content and name are each counted as text.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Message<'a> {
    /// The role, such as `"user"`.
    pub role: &'a str,
    /// The participant's name, when the message has one.
    pub name: Option<&'a str>,
    /// The message text.
    pub content: &'a str,
}

/// Chat messages with the framing to add around them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Messages<'a> {
    /// The messages, in order.
    pub messages: &'a [Message<'a>],
    /// The fixed tokens added around them.
    pub framing: Framing,
}

impl Countable for Messages<'_> {
    #[inline]
    fn texts(&self, each: &mut dyn FnMut(&str)) {
        for message in self.messages {
            each(message.role);
            each(message.content);
            if let Some(name) = message.name {
                each(name);
            }
        }
    }

    #[inline]
    fn overhead(&self) -> usize {
        Flattened(*self).overhead()
    }
}

/// One step of a [`Request`], in the order the provider reads them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Item<'a> {
    /// Starts the system prompt. The parts that follow belong to it.
    System,
    /// Starts a message. The parts that follow belong to it.
    Message {
        /// The role, such as `"user"`.
        role: &'a str,
        /// The participant's name, when the message has one.
        name: Option<&'a str>,
    },
    /// Content of the system prompt or message that started last.
    Part(ContentPart<'a>),
    /// A tool definition, as JSON.
    Tool(&'a str),
    /// A field in a rendered function definition and its surrounding controls.
    FunctionField { text: &'a str, overhead: usize },
    /// A limit on how the model may use the tools.
    ToolChoice(ToolChoice),
    /// Starts a tool call in the message that started last. Its name and input follow as text
    /// parts.
    ToolCall {
        /// How many top-level inputs the call has.
        inputs: usize,
    },
}

/// A tool choice that changes the framing. Free choice with parallel calls is the default.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ToolChoice {
    /// The model may call at most one tool at a time.
    Serial,
    /// The model must call some tool.
    Any,
    /// The model must call one named tool.
    Tool,
}

/// What a request contains that [`Framing`] adds tokens for.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct FramedItems {
    pub(crate) messages: usize,
    names: usize,
    system: bool,
    tools: bool,
    choice: Option<ToolChoice>,
    /// Tool calls in the message that started last.
    calls: usize,
    single_calls: usize,
    parallel_turns: usize,
    parallel_calls: usize,
    inputs: usize,
}

impl FramedItems {
    /// Records the next item of the request.
    pub fn see(&mut self, item: Item<'_>) {
        match item {
            Item::System => self.system = true,
            Item::Message { name, .. } => {
                self.messages += 1;
                self.names += usize::from(name.is_some());
                self.calls = 0;
            }
            Item::Tool(_) | Item::FunctionField { .. } => self.tools = true,
            Item::ToolChoice(choice) => self.choice = Some(choice),
            Item::ToolCall { inputs } => {
                self.inputs += inputs;
                self.calls += 1;
                match self.calls {
                    1 => self.single_calls += 1,
                    2 => {
                        self.single_calls -= 1;
                        self.parallel_turns += 1;
                        self.parallel_calls += 2;
                    }
                    _ => self.parallel_calls += 1,
                }
            }
            Item::Part(_) => {}
        }
    }

    /// The tokens `framing` adds around the items seen.
    pub fn overhead(&self, framing: &Framing) -> usize {
        let tools = &framing.tools;
        // 64 bits even where `usize` is 32, so every build gets the same total.
        let times = |tokens: usize, count: usize| tokens as u64 * count as u64;
        let mut tokens = times(framing.per_message, self.messages)
            + times(framing.per_name, self.names)
            + times(tools.single_call, self.single_calls)
            + times(tools.parallel_turn, self.parallel_turns)
            + times(tools.parallel_call, self.parallel_calls)
            + times(tools.per_input, self.inputs)
            + framing.reply as u64;
        if self.system {
            tokens += framing.system as u64;
        }
        if self.tools {
            tokens += match self.choice {
                None => tools.present,
                Some(ToolChoice::Serial) => tools.present_serial,
                Some(ToolChoice::Any) => tools.present + tools.choice_any,
                Some(ToolChoice::Tool) => tools.present + tools.choice_tool,
            } as u64;
        }
        usize::try_from(tokens).unwrap_or(usize::MAX)
    }
}

/// The prompt selected by Cohere Chat settings.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CoherePrompt {
    Strict,
    ThinkingDisabled,
    JsonObject,
    /// Number of text documents emitted as separate text parts.
    Documents(usize),
    /// An unsupported setting or combination requires generic framing.
    Unmeasured,
}

/// A whole provider request: system prompt, messages and tools, with their boundaries kept.
///
/// Unlike [`Countable`], a counter can tell framing from content, so a model whose estimate
/// already includes framing does not charge it again for every text.
pub trait Request {
    /// Whether the request uses settings covered by the single-user training data.
    fn calibration_eligible(&self) -> bool {
        true
    }

    /// The fixed tokens this request format adds, for models without a framing of their own.
    fn framing(&self) -> Framing;

    /// Independent, unframed texts to estimate separately instead of scoring a conversation.
    fn raw_texts(&self) -> Option<&[String]> {
        None
    }

    /// Calls `each` with every item, in order.
    fn visit(&self, each: &mut dyn FnMut(Item<'_>));

    /// Whether settings add prompt content beyond the items emitted by `visit`.
    fn has_prompt_settings(&self) -> bool {
        false
    }

    /// A provider-specific alternative to the default Cohere prompt.
    fn cohere_prompt(&self) -> Option<CoherePrompt> {
        None
    }

    /// Visits items grouped into turns for a whole-request estimator. A provider may
    /// represent parallel calls as separate messages when counting each text on its own.
    fn visit_joint(&self, each: &mut dyn FnMut(Item<'_>)) {
        self.visit(each);
    }

    /// Visit items after model resolution. Providers can render tool schemas for
    /// the selected frame, keeping the same turn grouping as `visit_joint`.
    fn visit_framed(&self, _frame: RequestFrame, joint: bool, each: &mut dyn FnMut(Item<'_>)) {
        if joint {
            self.visit_joint(each);
        } else {
            self.visit(each);
        }
    }
}

impl<T: Request + ?Sized> Request for &T {
    fn calibration_eligible(&self) -> bool {
        (**self).calibration_eligible()
    }

    #[inline]
    fn framing(&self) -> Framing {
        (**self).framing()
    }

    fn raw_texts(&self) -> Option<&[String]> {
        (**self).raw_texts()
    }

    #[inline]
    fn visit(&self, each: &mut dyn FnMut(Item<'_>)) {
        (**self).visit(each)
    }

    fn has_prompt_settings(&self) -> bool {
        (**self).has_prompt_settings()
    }

    fn cohere_prompt(&self) -> Option<CoherePrompt> {
        (**self).cohere_prompt()
    }

    fn visit_joint(&self, each: &mut dyn FnMut(Item<'_>)) {
        (**self).visit_joint(each)
    }

    fn visit_framed(&self, frame: RequestFrame, joint: bool, each: &mut dyn FnMut(Item<'_>)) {
        (**self).visit_framed(frame, joint, each)
    }
}

impl Request for Messages<'_> {
    #[inline]
    fn framing(&self) -> Framing {
        self.framing
    }

    fn visit(&self, each: &mut dyn FnMut(Item<'_>)) {
        Message::visit_all(self.messages.iter().copied(), false, each);
    }

    fn visit_joint(&self, each: &mut dyn FnMut(Item<'_>)) {
        Message::visit_all(self.messages.iter().copied(), true, each);
    }
}

impl<'a> Message<'a> {
    /// Leading unnamed system turns form the blocks of one Anthropic system prompt.
    pub fn leading_system_count(messages: impl Iterator<Item = Self>) -> usize {
        messages
            .take_while(|m| m.role == "system" && m.name.is_none())
            .count()
    }

    /// Emit chat turns, grouping leading system blocks for a joint request fit.
    pub fn visit_all(
        messages: impl Iterator<Item = Self> + Clone,
        joint: bool,
        each: &mut dyn FnMut(Item<'_>),
    ) {
        let system = if joint {
            Self::leading_system_count(messages.clone())
        } else {
            0
        };
        if system > 0 {
            each(Item::System);
        }
        for (index, message) in messages.enumerate() {
            if index >= system {
                each(Item::Message {
                    role: message.role,
                    name: message.name,
                });
            }
            each(Item::Part(ContentPart::Text(message.content)));
        }
    }
}

/// A [`Request`] as a [`Countable`], for tokenizers that count each text on its own: roles, names,
/// content and tools are texts, and [`Request::framing`] is the overhead.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Flattened<R>(pub R);

impl<R: Request> Countable for Flattened<R> {
    fn texts(&self, each: &mut dyn FnMut(&str)) {
        visit_texts(&self.0, true, each);
    }

    fn images(&self, each: &mut dyn FnMut(ImageInput)) {
        self.0.visit(&mut |item| {
            if let Item::Part(ContentPart::Image(image)) = item {
                each(image);
            }
        });
    }

    fn audio(&self, each: &mut dyn FnMut(AudioInput)) {
        self.0.visit(&mut |item| {
            if let Item::Part(ContentPart::Audio(audio)) = item {
                each(audio);
            }
        });
    }

    fn video(&self, each: &mut dyn FnMut(VideoInput)) {
        self.0.visit(&mut |item| {
            if let Item::Part(ContentPart::Video(video)) = item {
                each(video);
            }
        });
    }

    fn overhead(&self) -> usize {
        let mut items = FramedItems::default();
        self.0.visit(&mut |item| items.see(item));
        items.overhead(&self.0.framing())
    }
}

fn visit_texts(request: &impl Request, roles: bool, each: &mut dyn FnMut(&str)) {
    request.visit(&mut |item| match item {
        Item::Message { role, name } => {
            if roles {
                each(role);
            }
            if let Some(name) = name {
                each(name);
            }
        }
        Item::Part(ContentPart::Text(text))
        | Item::Tool(text)
        | Item::FunctionField { text, .. } => each(text),
        Item::System | Item::Part(_) | Item::ToolChoice(_) | Item::ToolCall { .. } => {}
    });
}

struct Rendered<R> {
    request: R,
    frame: RequestFrame,
}

impl<R: Request> Request for Rendered<R> {
    fn framing(&self) -> Framing {
        self.request.framing()
    }

    fn visit(&self, each: &mut dyn FnMut(Item<'_>)) {
        self.request
            .visit_framed(self.frame, self.frame.is_anthropic(), each);
    }
}

/// Model-specific request rendering for a raw-text counter. The default uses
/// the request format's framing and counts role labels as text.
#[derive(Clone, Copy, Debug, Default)]
pub struct RequestFrame {
    pub(crate) raw: Option<RawFrame>,
}

impl RequestFrame {
    /// Select the measured framing of a bundled model, if available.
    pub fn for_model(model: &str) -> Self {
        let frames = crate::model::RAW_FRAMINGS;
        let raw = frames
            .binary_search_by_key(&model, |&(id, _)| id)
            .ok()
            .map(|i| frames[i].1);
        Self { raw }
    }

    /// Preserve an explicit catalog selection, including aliases with no provider.
    pub fn from_spec(spec: &crate::ModelSpec) -> Self {
        Self {
            raw: spec.raw_frame(),
        }
    }

    /// Whether this frame uses Cohere Chat defaults.
    pub fn is_cohere(self) -> bool {
        matches!(self.raw, Some(RawFrame::Cohere { .. }))
    }

    /// Mistral renders roles as controls and wraps function definitions in an array.
    pub fn is_mistral(self) -> bool {
        matches!(self.raw, Some(RawFrame::Mistral(_)))
    }

    /// Anthropic uses one system prompt and groups parallel calls into one turn.
    pub fn is_anthropic(self) -> bool {
        matches!(self.raw, Some(RawFrame::Anthropic(_)))
    }

    /// Fixed function-list prefix and whether the template expands object properties.
    pub fn openai_functions(self) -> Option<(usize, bool)> {
        match self.raw {
            Some(RawFrame::OpenAiChat {
                tool_prefix,
                expanded_properties,
                ..
            }) => Some((usize::from(tool_prefix), expanded_properties)),
            _ => None,
        }
    }

    /// Expose the text and overhead of a request to a counter.
    pub fn flatten<R: Request>(mut self, request: R) -> impl Countable {
        if matches!(
            self.raw,
            Some(RawFrame::OpenAi(_) | RawFrame::OpenAiChat { .. })
        ) && (request.framing() != Framing::OPENAI
            || request.has_prompt_settings()
            || !measured_openai_request(&request, self))
        {
            self.raw = None;
        }

        // Keep rendering Cohere documents even when the overhead must
        // fall back to generic framing.
        let render_frame = self;
        let mut cohere_overhead = None;
        if self.is_cohere() {
            cohere_overhead = measured_cohere_overhead(&request, self);
            if cohere_overhead.is_none() {
                self.raw = None;
            }
        }
        FramedRequest {
            cohere_overhead,
            request: Rendered {
                request,
                frame: render_frame,
            },
            frame: self,
        }
    }
}

// Only apply measured controls to unnamed text turns and supported functions.
// A single-user measurement alone cannot predict a conversation.
fn measured_openai_request(request: &impl Request, frame: RequestFrame) -> bool {
    let single = matches!(frame.raw, Some(RawFrame::OpenAi(_)));
    let mut needs_text = false;
    let mut user = false;
    let mut valid = true;
    request.visit_framed(frame, false, &mut |item| match item {
        Item::FunctionField { .. } if !single => {}
        Item::Message {
            role: role @ ("user" | "assistant" | "system" | "developer"),
            name: None,
        } if !needs_text && (!single || (!user && role == "user")) => {
            needs_text = true;
            user |= role == "user";
        }
        Item::Part(ContentPart::Text(text)) if needs_text && !text.is_empty() => needs_text = false,
        _ => valid = false,
    });
    valid && user && !needs_text
}

// Cohere measures the whole system + first user wrapper separately. A system
// prompt can replace hundreds of default tokens, so an additive cost is insufficient.
fn measured_cohere_overhead(request: &impl Request, frame: RequestFrame) -> Option<usize> {
    let Some(RawFrame::Cohere {
        first_user,
        system_user,
        next_user,
        assistant,
        per_image,
        first_image_extra,
        tool_user,
        next_tool,
        strict_user,
        thinking_disabled_user,
        json_user,
        document_user,
        next_document,
    }) = frame.raw
    else {
        return None;
    };
    let prompt = request.cohere_prompt();
    if request.framing() != Framing::OPENAI || (prompt.is_none() && request.has_prompt_settings()) {
        return None;
    }

    let mut total = usize::from(first_user);
    let mut users = 0;
    let mut messages = 0;
    let mut images = 0;
    let mut tools = 0;
    let mut user_turn = false;
    let mut needs_content = false;
    let mut valid = true;
    request.visit_framed(frame, false, &mut |item| match item {
        Item::Message { role, name: None } if !needs_content => {
            match role {
                "system" if messages == 0 => total = usize::from(system_user),
                "user" => {
                    if users > 0 {
                        total += usize::from(next_user);
                    }
                    users += 1;
                }
                "assistant" if user_turn => total += usize::from(assistant),
                _ => valid = false,
            }
            user_turn = role == "user";
            messages += 1;
            needs_content = true;
        }
        Item::Part(ContentPart::Text(text)) if messages > 0 && !text.is_empty() => {
            needs_content = false;
        }
        Item::Part(ContentPart::Image(_)) if user_turn && per_image > 0 => {
            images += 1;
            needs_content = false;
        }
        Item::Tool(_) => tools += 1,
        _ => valid = false,
    });
    if !valid || !user_turn || needs_content {
        return None;
    }
    if let Some(prompt) = prompt {
        if messages != 1 || tools > 0 || images > 0 {
            return None;
        }
        let wrapper = match prompt {
            CoherePrompt::Unmeasured => return None,
            CoherePrompt::Strict => strict_user,
            CoherePrompt::ThinkingDisabled => thinking_disabled_user,
            CoherePrompt::JsonObject => json_user,
            CoherePrompt::Documents(count) => {
                let additional = count
                    .checked_sub(1)?
                    .checked_mul(usize::from(next_document))?;
                return usize::from(document_user)
                    .checked_add(additional)
                    .filter(|_| document_user > 0);
            }
        };
        return (wrapper > 0).then_some(usize::from(wrapper));
    }
    if tools > 0 {
        // Only the first text-only user turn was probed with function definitions.
        // Their compact JSON is counted separately as text.
        return (tool_user > 0 && messages == 1 && images == 0)
            .then(|| usize::from(tool_user) + (tools - 1) * usize::from(next_tool));
    }
    if images > 0 {
        total += usize::from(first_image_extra) + images * usize::from(per_image);
    }
    Some(total)
}

fn openai_overhead(request: &impl Request, first_user: u16, assistant_extra: u16) -> usize {
    let mut total = usize::from(first_user);
    let mut first = true;
    request.visit(&mut |item| match item {
        Item::FunctionField { overhead, .. } => total += overhead,
        Item::Message { role, .. } => {
            if !first {
                total += 4;
            }
            if role == "assistant" {
                total += usize::from(assistant_extra);
            }
            first = false;
        }
        _ => {}
    });
    total
}

fn grok_overhead(request: &impl Request, first_user: u16) -> usize {
    let mut total = 0;
    let mut previous = None;
    let mut in_calls = false;
    request.visit(&mut |item| {
        let role = match item {
            Item::Message { role, .. } => role,
            Item::System => "system",
            Item::ToolCall { .. } => {
                // Each extra Chat call adds two controls around its name and input.
                total += 2 * usize::from(in_calls);
                in_calls = true;
                return;
            }
            _ => return,
        };
        in_calls = false;
        let assistant = role == "assistant";
        total += match previous {
            None => usize::from(first_user) + 2 * usize::from(assistant),
            Some("tool") if role == "tool" => 4,
            Some(last) if last == role => 1,
            Some(_) if assistant => 5,
            Some(_) => 3,
        };
        previous = Some(match role {
            "assistant" => "assistant",
            "user" => "user",
            "system" => "system",
            "tool" => "tool",
            _ => "other",
        });
    });
    total
}

fn anthropic_overhead(request: &impl Request, framing: Framing) -> usize {
    let mut items = FramedItems::default();
    let mut previous = None;
    let mut continuation = false;
    let mut separators = 0;
    request.visit(&mut |item| {
        if let Item::Message { role, .. } = item {
            let user = role == "user";
            if previous == Some(user) {
                // Preserve the turn's parallel call count across message boundaries.
                continuation = items.calls == 0;
                return;
            }
            previous = Some(user);
        } else if continuation && matches!(item, Item::Part(ContentPart::Text(_))) {
            separators += 1;
        }
        continuation = false;
        items.see(item);
    });
    items.overhead(&framing).saturating_add(separators)
}

struct FramedRequest<R> {
    cohere_overhead: Option<usize>,
    request: R,
    frame: RequestFrame,
}

impl<R: Request> Countable for FramedRequest<R> {
    fn texts(&self, each: &mut dyn FnMut(&str)) {
        visit_texts(&self.request, self.frame.raw.is_none(), each);
    }

    fn images(&self, each: &mut dyn FnMut(ImageInput)) {
        Flattened(&self.request).images(each);
    }

    fn audio(&self, each: &mut dyn FnMut(AudioInput)) {
        Flattened(&self.request).audio(each);
    }

    fn video(&self, each: &mut dyn FnMut(VideoInput)) {
        Flattened(&self.request).video(each);
    }

    fn overhead(&self) -> usize {
        let first_user = match self.frame.raw {
            None => return Flattened(&self.request).overhead(),
            Some(RawFrame::OpenAi(cost)) => return usize::from(cost),
            Some(RawFrame::OpenAiChat {
                first_user,
                assistant_extra,
                ..
            }) => return openai_overhead(&self.request, first_user, assistant_extra),
            Some(RawFrame::Cohere { .. }) => return self.cohere_overhead.unwrap_or_default(),
            Some(RawFrame::Grok(cost)) => return grok_overhead(&self.request, cost),
            Some(RawFrame::Anthropic(frame)) => return anthropic_overhead(&self.request, frame),
            Some(RawFrame::Mistral(cost)) => cost,
        };
        // Responses probes: two user controls, one assistant terminator.
        // Adjacent user turns share a boundary. Loose parts have no frame.
        let mut total = 0;
        let mut seen_user = false;
        let mut previous_user = false;
        self.request.visit(&mut |item| match item {
            Item::Message { role: "user", .. } => {
                total += if !seen_user {
                    usize::from(first_user)
                } else if previous_user {
                    1
                } else {
                    2
                };
                seen_user = true;
                previous_user = true;
            }
            Item::System
            | Item::Message {
                role: "system" | "developer",
                ..
            } => {
                total += 2;
                previous_user = false;
            }
            Item::Message { .. } => {
                total += 1;
                previous_user = false;
            }
            Item::Tool(_) => total += 2,
            _ => {}
        });
        total
    }
}
