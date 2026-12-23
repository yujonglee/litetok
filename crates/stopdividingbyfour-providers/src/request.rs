use std::sync::OnceLock;

use base64::{
    alphabet,
    engine::{DecodePaddingMode, GeneralPurpose, GeneralPurposeConfig},
    Engine,
};
use serde::Deserialize;
use serde_json::Value;
use stopdividingbyfour_runtime::{
    binding::messages, image_dimensions, AudioFormat, AudioInput, ContentPart, Framing,
    ImageDetail, ImageInput, Item, Model, ModelSpec, Request, RequestEstimate, RequestFrame,
    TextTokenizer, ToolChoice,
};

use crate::{json, Error, Result};

const BASE64: GeneralPurpose = GeneralPurpose::new(
    &alphabet::STANDARD,
    GeneralPurposeConfig::new().with_decode_padding_mode(DecodePaddingMode::Indifferent),
);

#[derive(Clone, Debug, Deserialize)]
#[serde(untagged)]
#[cfg_attr(feature = "specta", derive(specta::Type), specta(inline))]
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
    frame: Option<RequestFrame>,
    items: Vec<Entry>,
    default_settings: bool,
    has_prompt_settings: bool,
}

#[derive(Clone, Debug)]
enum Entry {
    System,
    Message { role: String, name: Option<String> },
    ResponseCall,
    Text(String),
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

impl ProviderRequest {
    pub(crate) fn new(model: String, framing: Framing) -> Self {
        Self {
            frame: Some(RequestFrame::default()),
            model,
            framing,
            items: Vec::new(),
            default_settings: true,
            has_prompt_settings: false,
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
        self.frame
            .unwrap_or_else(|| RequestFrame::for_model(&self.model))
    }

    /// The body's `model`.
    pub fn model(&self) -> &str {
        &self.model
    }

    /// Estimates the request's input tokens with its own model.
    pub fn estimate(&self) -> Result<RequestEstimate> {
        self.estimate_with(Model::from_id)
    }

    /// Substitute raw weights for a request with known Mistral framing but no
    /// local tokenizer (Codestral). Call only after normal resolution misses.
    pub fn substitute_estimator(&self, tokenizer: &str) -> Option<TextTokenizer> {
        if !self.frame().is_mistral() {
            return None;
        }
        stopdividingbyfour_runtime::fallback_text_estimator(Some(tokenizer))
            .map(|(weights, _)| weights)
    }

    fn substitute_model(&self, tokenizer: &str) -> Option<Model> {
        let weights = self.substitute_estimator(tokenizer)?;
        Model::from_spec(&self.model, &ModelSpec::text(weights.name())?).ok()
    }

    /// [`estimate`](Self::estimate), with `resolve` finding the model by its ID.
    pub fn estimate_with(
        &self,
        resolve: impl FnOnce(&str) -> stopdividingbyfour_runtime::Result<Model>,
    ) -> Result<RequestEstimate> {
        let (model, frame) = match resolve(&self.model) {
            Err(error @ stopdividingbyfour_runtime::Error::UnknownModel { .. }) => (
                self.substitute_model(&self.model).ok_or(error)?,
                self.frame(),
            ),
            result => {
                let model = result?;
                let frame = self.frame.unwrap_or_else(|| model.request_frame());
                let model = if frame.is_mistral() {
                    model.with_substitute_text()
                } else {
                    model
                };
                (model, frame)
            }
        };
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
        if self.frame.is_none() {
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
                Entry::Text(text) => Item::Part(ContentPart::Text(text)),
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
