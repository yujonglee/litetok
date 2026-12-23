use std::sync::OnceLock;

use base64::{
    alphabet,
    engine::{DecodePaddingMode, GeneralPurpose, GeneralPurposeConfig},
    Engine,
};
use macro_rules_attribute::apply;
use serde_json::Value;
use stopdividingbyfour_runtime::{
    binding::messages, image_dimensions, AudioFormat, AudioInput, CoherePrompt, ContentPart,
    Framing, ImageDetail, ImageInput, Item, Model, Request, RequestEstimate, RequestFrame,
    TextTokenizer, ToolChoice,
};

use crate::{json, Error, Result};

const BASE64: GeneralPurpose = GeneralPurpose::new(
    &alphabet::STANDARD,
    GeneralPurposeConfig::new().with_decode_padding_mode(DecodePaddingMode::Indifferent),
);

#[apply(wire_type)]
#[serde(untagged)]
#[cfg_attr(feature = "schemars", schemars(inline))]
pub(crate) enum Content<P> {
    Text(String),
    Parts(Vec<P>),
}

/// Any provider's request, reduced to what is counted.
#[derive(Clone, Debug)]
pub struct ProviderRequest {
    model: String,
    framing: Framing,
    // TryFrom has no catalog yet. An explicit into_request frame is authoritative.
    pub(crate) frame: Option<RequestFrame>,
    items: Vec<Entry>,
    default_settings: bool,
    has_prompt_settings: bool,
    pub(crate) cohere_prompt: Option<CoherePrompt>,
}

#[derive(Clone, Debug)]
enum Entry {
    System,
    Message { role: String, name: Option<String> },
    ResponseCall,
    Text(String),
    CohereDocument(String),
    Image(ImageInput),
    Audio(AudioInput),
    Tool(String),
    PendingTools(Box<PendingTools>),
    ToolChoice(ToolChoice),
    ToolCall { inputs: usize },
}

// A preconverted request can be reused with different model handles. Cache
// each rendering on first use since counting visits the request several times.
#[derive(Clone, Debug)]
struct PendingTools {
    values: Vec<Value>,
    legacy: bool,
    compact: OnceLock<Vec<String>>,
    mistral: OnceLock<String>,
}

impl PendingTools {
    fn visit(&self, frame: RequestFrame, each: &mut dyn FnMut(Item<'_>)) {
        if let Some((prefix, expanded)) = frame.openai_functions() {
            if self.values.iter().all(simple_function) {
                for (i, tool) in self.values.iter().enumerate() {
                    visit_function(tool, if i == 0 { prefix } else { 0 }, expanded, each);
                }
                return;
            }
        }
        if frame.is_mistral() {
            let tools = self
                .mistral
                .get_or_init(|| json::mistral_tools(self.values.clone(), self.legacy));
            each(Item::Tool(tools));
        } else {
            let tools = self
                .compact
                .get_or_init(|| self.values.iter().map(json::to_string).collect());
            for tool in tools {
                each(Item::Tool(tool));
            }
        }
    }
}

// Responses gives function fields directly, Chat nests them under "function".
// Keep the full JSON for schemas beyond the measured flat, scalar subset.
fn simple_function(tool: &Value) -> bool {
    if tool["type"] != "function" {
        return false;
    }
    let function = tool.get("function").unwrap_or(tool);
    let parameters = &function["parameters"];
    if !function["name"].is_string() || parameters["type"] != "object" {
        return false;
    }
    let Some(object) = parameters.as_object() else {
        return false;
    };
    if object
        .get("additionalProperties")
        .is_some_and(|value| !value.is_boolean())
    {
        return false;
    }
    if object.keys().any(|key| {
        !matches!(
            key.as_str(),
            "type" | "properties" | "required" | "additionalProperties"
        )
    }) {
        return false;
    }
    object.get("properties").is_none_or(|properties| {
        properties
            .as_object()
            .is_some_and(|fields| fields.values().all(scalar_field))
    })
}

fn scalar_field(field: &Value) -> bool {
    matches!(
        field["type"].as_str(),
        Some("string" | "number" | "integer" | "boolean")
    ) && field.as_object().is_some_and(|object| {
        object
            .keys()
            .all(|key| matches!(key.as_str(), "type" | "description"))
    })
}

fn visit_description(field: &Value, each: &mut dyn FnMut(Item<'_>)) {
    if let Some(text) = field["description"].as_str().filter(|s| !s.is_empty()) {
        each(Item::FunctionField { text, overhead: 2 });
    }
}

fn visit_function(tool: &Value, prefix: usize, expanded: bool, each: &mut dyn FnMut(Item<'_>)) {
    let function = tool.get("function").unwrap_or(tool);
    let fields = function["parameters"]["properties"].as_object();
    let expanded = expanded && fields.is_some();
    // A bare function costs seven tokens including its one-token name.
    // The expanded template adds thirteen for the properties block.
    each(Item::FunctionField {
        text: function["name"].as_str().expect("checked function"),
        overhead: prefix + if expanded { 19 } else { 6 },
    });
    visit_description(function, each);
    if let Some(fields) = fields {
        for (i, (name, field)) in fields.iter().enumerate() {
            let overhead = match (i, expanded) {
                (0, true) => 2,
                (0, false) => 5,
                _ => 3,
            };
            each(Item::FunctionField {
                text: name,
                overhead,
            });
            visit_description(field, each);
        }
    }
}

impl ProviderRequest {
    pub(crate) fn new(model: String, framing: Framing) -> Self {
        Self {
            frame: None,
            model,
            framing,
            items: Vec::new(),
            default_settings: true,
            has_prompt_settings: false,
            cohere_prompt: None,
        }
    }

    pub(crate) fn chat(model: String, frame: Option<RequestFrame>) -> Self {
        Self {
            frame,
            ..Self::new(model, Framing::OPENAI)
        }
    }

    /// The explicit frame, or the bundled frame before model resolution.
    pub fn frame(&self) -> RequestFrame {
        self.resolved_frame(RequestFrame::for_model(&self.model))
    }

    fn resolved_frame(&self, selected: RequestFrame) -> RequestFrame {
        let frame = self.frame.unwrap_or(selected);
        if self.framing == Framing::OPENAI || frame.is_anthropic() {
            frame
        } else {
            RequestFrame::default()
        }
    }

    /// The body's `model`.
    pub fn model(&self) -> &str {
        &self.model
    }

    /// Estimates the request's input tokens with its own model.
    pub fn estimate(&self) -> Result<RequestEstimate> {
        self.estimate_with(Model::from_id)
    }

    /// Substitute raw weights after a local counter miss, independently of framing.
    pub fn substitute_estimator(&self, tokenizer: &str) -> Option<TextTokenizer> {
        stopdividingbyfour_runtime::fallback_text_estimator(Some(tokenizer))
            .map(|(weights, _)| weights)
    }

    /// [`estimate`](Self::estimate), with `resolve` finding the model by its ID.
    pub fn estimate_with(
        &self,
        resolve: impl FnOnce(&str) -> stopdividingbyfour_runtime::Result<Model>,
    ) -> Result<RequestEstimate> {
        self.estimate_resolved(&Model::resolve_request(&self.model, resolve)?)
    }

    pub(crate) fn estimate_resolved(&self, model: &Model) -> Result<RequestEstimate> {
        let frame = self.resolved_frame(model.request_frame());
        self.check_text_size(frame, i32::MAX as usize)?;
        let mut estimate = model.estimate_request_with_frame(self, frame)?;
        estimate.calibrated &= self.default_settings;
        Ok(estimate)
    }

    fn check_text_size(&self, frame: RequestFrame, limit: usize) -> Result<()> {
        // Include every text that Model::estimate_joint adds to its estimator.
        let mut bytes = 0usize;
        self.visit_framed(frame, false, &mut |entry| {
            if let Item::Part(ContentPart::Text(text))
            | Item::Tool(text)
            | Item::FunctionField { text, .. }
            | Item::Message {
                name: Some(text), ..
            } = entry
            {
                bytes = bytes.saturating_add(text.len());
            }
        });
        if bytes > limit {
            return Err(Error::TextTooLong);
        }
        Ok(())
    }

    /// Records settings that add tokens this crate does not count.
    pub(crate) fn uses_settings(&mut self) {
        self.default_settings = false;
        self.has_prompt_settings = true;
    }

    pub(crate) fn system(&mut self) {
        self.items.push(Entry::System);
    }

    pub(crate) fn message(&mut self, role: impl Into<String>, name: Option<String>) {
        self.items.push(Entry::Message {
            role: role.into(),
            name,
        });
    }

    pub(crate) fn text(&mut self, text: String) {
        self.items.push(Entry::Text(text));
    }

    pub(crate) fn cohere_document(&mut self, text: String) {
        self.items.push(Entry::CohereDocument(text));
    }

    pub(crate) fn content<P>(
        &mut self,
        content: Content<json::Tagged<P>>,
        parent: Option<&Path<'_>>,
        field: &'static str,
        push: fn(&mut Self, P, &Path<'_>) -> Result<()>,
    ) -> Result<()> {
        match content {
            Content::Text(text) => self.text(text),
            Content::Parts(parts) => {
                for (i, json::Tagged(part)) in parts.into_iter().enumerate() {
                    push(self, part, &Path::new(parent, field, i))?;
                }
            }
        }
        Ok(())
    }

    pub(crate) fn json(&mut self, value: &Value) {
        self.text(json::to_string(value));
    }

    pub(crate) fn tools(&mut self, tools: Option<Vec<Value>>, field: &'static str) -> Result<()> {
        let Some(tools) = tools.filter(|tools| !tools.is_empty()) else {
            return Ok(());
        };
        for (i, tool) in tools.iter().enumerate() {
            if let Some("mcp" | "mcp_toolset") = tool["type"].as_str() {
                return Err(Path::new(None, field, i)
                    .unsupported("the tools of an MCP server are not in the request"));
            }
        }
        let legacy = field == "functions";
        if self
            .frame
            .is_none_or(|frame| frame.openai_functions().is_some())
        {
            self.items.push(Entry::PendingTools(Box::new(PendingTools {
                values: tools,
                legacy,
                compact: OnceLock::new(),
                mistral: OnceLock::new(),
            })));
        } else if self.frame().is_mistral() {
            self.items
                .push(Entry::Tool(json::mistral_tools(tools, legacy)));
        } else {
            for tool in tools {
                self.items.push(Entry::Tool(json::to_string(&tool)));
            }
        }
        Ok(())
    }

    pub(crate) fn tool_choice(&mut self, choice: ToolChoice) {
        self.items.push(Entry::ToolChoice(choice));
    }

    pub(crate) fn openai_settings(&mut self, format: Option<&Value>, reasoning: Option<Value>) {
        if format.is_some_and(|f| !f["type"].is_null() && f["type"] != "text") {
            self.uses_settings();
        }
        // Astra counts the same prompt across reasoning efforts and summaries.
        // A joint estimator still needs default settings to claim calibration.
        if reasoning.is_some() {
            self.default_settings = false;
        }
    }

    pub(crate) fn openai_choice(&mut self, choice: Option<Value>, parallel: Option<Value>) {
        let choice = choice.unwrap_or(Value::Null);
        if choice == "required" {
            self.tool_choice(ToolChoice::Any);
        } else if let Some(kind @ ("function" | "custom")) = choice["type"].as_str() {
            if choice["name"].is_string() || choice[kind]["name"].is_string() {
                self.tool_choice(ToolChoice::Tool);
            }
        } else if (choice.is_null() || choice == "auto") && parallel == Some(Value::Bool(false)) {
            self.tool_choice(ToolChoice::Serial);
        }
    }

    pub(crate) fn response_call(&mut self, name: String, input: String) {
        self.items.push(Entry::ResponseCall);
        self.openai_call(name, input);
    }

    pub(crate) fn openai_call(&mut self, name: String, input: String) {
        // Arguments can be incomplete JSON or free-form custom tool input.
        let inputs = match serde_json::from_str(&input) {
            Ok(Value::Object(object)) => object.len(),
            _ => 0,
        };
        self.tool_call(inputs);
        self.text(name);
        self.text(input);
    }

    /// Starts a tool call. The caller adds its name and input as texts.
    pub(crate) fn tool_call(&mut self, inputs: usize) {
        self.items.push(Entry::ToolCall { inputs });
    }

    pub(crate) fn audio_base64(&mut self, data: &str, format: &str, path: &Path<'_>) -> Result<()> {
        let format = format
            .parse::<AudioFormat>()
            .map_err(|_| path.unsupported("audio format must be wav or mp3"))?;
        let bytes = BASE64
            .decode(data)
            .map_err(|_| path.unsupported("audio data is not valid base64"))?;
        let ms = format
            .duration_ms(&bytes)
            .ok_or_else(|| path.unsupported(messages::INVALID_AUDIO))?;
        self.items.push(Entry::Audio(AudioInput::from_ms(ms)));
        Ok(())
    }

    pub(crate) fn image_base64(
        &mut self,
        data: &str,
        detail: ImageDetail,
        path: &Path<'_>,
    ) -> Result<()> {
        let bytes = BASE64
            .decode(data)
            .map_err(|_| path.unsupported("image data is not valid base64"))?;
        let size = image_dimensions(&bytes).map_err(|error| path.unsupported(error.message()))?;
        self.items.push(Entry::Image(ImageInput {
            width: size.width,
            height: size.height,
            detail,
        }));
        Ok(())
    }

    /// An OpenAI image, which is a URL that may hold the image itself.
    pub(crate) fn image_url(
        &mut self,
        url: Option<&str>,
        detail: Option<&str>,
        path: &Path<'_>,
    ) -> Result<()> {
        let detail = detail
            .unwrap_or("auto")
            .parse()
            .map_err(|_| path.unsupported("this image detail is not supported"))?;
        let data = url
            .and_then(|url| url.strip_prefix("data:"))
            .and_then(|url| url.split_once(";base64,"))
            .ok_or_else(|| path.unsupported(IMAGE_NOT_INLINE))?
            .1;
        self.image_base64(data, detail, path)
    }
}

pub(crate) const IMAGE_NOT_INLINE: &str =
    "the size of an image given by URL or file ID is unknown; send it as base64";

impl Request for ProviderRequest {
    fn calibration_eligible(&self) -> bool {
        self.default_settings
    }

    fn framing(&self) -> Framing {
        self.framing
    }

    fn has_prompt_settings(&self) -> bool {
        self.has_prompt_settings
    }

    fn cohere_prompt(&self) -> Option<CoherePrompt> {
        self.cohere_prompt
    }

    fn visit(&self, each: &mut dyn FnMut(Item<'_>)) {
        self.visit_framed(self.frame(), false, each);
    }

    fn visit_joint(&self, each: &mut dyn FnMut(Item<'_>)) {
        self.visit_framed(self.frame(), true, each);
    }

    fn visit_framed(&self, frame: RequestFrame, joint: bool, each: &mut dyn FnMut(Item<'_>)) {
        let mut in_calls = false;
        for entry in &self.items {
            each(match entry {
                Entry::System => Item::System,
                Entry::Message { role, name } => {
                    in_calls = false;
                    Item::Message {
                        role,
                        name: name.as_deref(),
                    }
                }
                // Consecutive Responses calls form one turn for a joint estimator.
                Entry::ResponseCall if joint && in_calls => continue,
                Entry::ResponseCall => {
                    in_calls = true;
                    Item::Message {
                        role: "assistant",
                        name: None,
                    }
                }
                Entry::CohereDocument(_) if !frame.is_cohere() => continue,
                Entry::Text(text) | Entry::CohereDocument(text) => {
                    Item::Part(ContentPart::Text(text))
                }
                Entry::Image(image) => Item::Part(ContentPart::Image(*image)),
                Entry::Audio(audio) => Item::Part(ContentPart::Audio(*audio)),
                Entry::Tool(tool) => Item::Tool(tool),
                Entry::PendingTools(tools) => {
                    tools.visit(frame, each);
                    continue;
                }
                Entry::ToolChoice(choice) => Item::ToolChoice(*choice),
                Entry::ToolCall { inputs } => Item::ToolCall { inputs: *inputs },
            });
        }
    }
}

/// Where in the body a value is, for errors.
pub(crate) struct Path<'a> {
    parent: Option<&'a Path<'a>>,
    field: &'static str,
    index: usize,
}

impl<'a> Path<'a> {
    pub fn new(parent: Option<&'a Self>, field: &'static str, index: usize) -> Self {
        Self {
            parent,
            field,
            index,
        }
    }

    pub fn unsupported(&self, reason: &'static str) -> Error {
        Error::Unsupported {
            path: self.to_string(),
            reason,
        }
    }
}

impl std::fmt::Display for Path<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        if let Some(parent) = self.parent {
            write!(f, "{parent}.")?;
        }
        write!(f, "{}[{}]", self.field, self.index)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_limit_includes_participant_names_in_bytes() {
        let mut request = ProviderRequest::new("claude-sonnet-5-5".into(), Framing::OPENAI);
        request.message("user", Some("Zoë".into()));
        request.text("Hi".into());
        request.check_text_size(request.frame(), 6).unwrap();
        assert!(matches!(
            request.check_text_size(request.frame(), 5),
            Err(Error::TextTooLong)
        ));
    }
}
