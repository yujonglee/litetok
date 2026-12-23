use macro_rules_attribute::apply;
use serde::Deserialize;
use serde_json::Value;
use stopdividingbyfour_runtime::{CoherePrompt, RequestFrame};

use crate::{
    json::{Object, Tagged},
    request::Path,
    Error, ProviderRequest, RequestBody, Result,
};

/// An OpenAI Chat Completions body (`POST /v1/chat/completions`).
#[apply(wire_type)]
#[serde(transparent)]
pub struct ChatCompletions(Object<Body>);

impl RequestBody for ChatCompletions {
    fn model(&self) -> &str {
        let Self(Object(body)) = self;
        &body.model
    }

    fn into_request(self, frame: RequestFrame) -> Result<ProviderRequest> {
        self.request(Some(frame))
    }
}

impl ChatCompletions {
    fn request(self, frame: Option<RequestFrame>) -> Result<ProviderRequest> {
        let Self(Object(body)) = self;
        let mut request = ProviderRequest::chat(body.model, frame);
        request.tools(body.tools, "tools")?;
        request.tools(body.functions, "functions")?;
        request.openai_choice(body.tool_choice, body.parallel_tool_calls);
        for (i, Object(message)) in body.messages.into_iter().enumerate() {
            push(&mut request, message, &Path::new(None, "messages", i))?;
        }
        // TryFrom has no resolved frame. Keep both interpretations until
        // the caller selects a model, which may come from a downloaded registry.
        if frame.is_none_or(|frame| !frame.is_cohere()) {
            request.openai_settings(body.response_format.as_ref(), body.reasoning_effort);
        }
        if frame.is_none_or(RequestFrame::is_cohere) {
            cohere_settings(
                &mut request,
                body.documents,
                body.safety_mode,
                body.thinking,
                body.response_format,
            );
        }
        Ok(request)
    }
}

#[apply(wire_type)]
#[cfg_attr(feature = "schemars", schemars(inline, transform = crate::types::chat_completions))]
struct Body {
    model: String,
    messages: Vec<Object<Message>>,
    tools: Option<Vec<Value>>,
    #[cfg_attr(feature = "schemars", schemars(with = "crate::types::Choice"))]
    tool_choice: Option<Value>,
    #[cfg_attr(feature = "schemars", schemars(with = "crate::types::Parallel"))]
    parallel_tool_calls: Option<Value>,
    #[cfg_attr(feature = "schemars", schemars(with = "crate::types::Settings"))]
    response_format: Option<Value>,
    #[cfg_attr(feature = "schemars", schemars(with = "crate::types::Effort"))]
    reasoning_effort: Option<Value>,
    functions: Option<Vec<Value>>,
    // Recognize Cohere prompt changes when a Chat body is submitted through
    // the common message format. These fields are outside the OpenAI schema.
    #[cfg_attr(feature = "schemars", schemars(skip))]
    documents: Option<Value>,
    #[cfg_attr(feature = "schemars", schemars(skip))]
    safety_mode: Option<Value>,
    #[cfg_attr(feature = "schemars", schemars(skip))]
    thinking: Option<Value>,
}

// Only isolated settings have measured wrappers. Preserve document text even
// when a combined setting or richer schema needs generic message framing.
fn cohere_settings(
    request: &mut ProviderRequest,
    documents: Option<Value>,
    safety: Option<Value>,
    thinking: Option<Value>,
    format: Option<Value>,
) {
    let documents = documents.filter(|docs| !docs.as_array().is_some_and(Vec::is_empty));
    let mut count = 0;
    if let Some(Value::Array(docs)) = &documents {
        for doc in docs {
            if let Some(text) = doc["data"]["text"].as_str().filter(|_| {
                doc.as_object().is_some_and(|o| o.len() == 1)
                    && doc["data"].as_object().is_some_and(|o| o.len() == 1)
            }) {
                request.cohere_document(text.to_owned());
                count += 1;
            } else {
                request.cohere_document(crate::json::to_string(doc));
            }
        }
    }
    let only_type = |value: &Value, kind: &str| {
        value["type"] == kind && value.as_object().is_some_and(|o| o.len() == 1)
    };
    let format = format.filter(|f| !only_type(f, "text"));
    let prompt = match (documents, safety, thinking, format) {
        (None, None, None, None) => return,
        (Some(Value::Array(docs)), None, None, None) if count == docs.len() => {
            CoherePrompt::Documents(count)
        }
        (None, Some(mode), None, None) if mode == "STRICT" => CoherePrompt::Strict,
        (None, None, Some(mode), None) if only_type(&mode, "disabled") => {
            CoherePrompt::ThinkingDisabled
        }
        (None, None, None, Some(mode)) if only_type(&mode, "json_object") => {
            CoherePrompt::JsonObject
        }
        _ => CoherePrompt::Unmeasured,
    };
    request.cohere_prompt = Some(prompt);
}

/// A message in a Chat Completions request.
#[apply(wire_type)]
#[cfg_attr(feature = "schemars", schemars(rename = "ChatMessage", transform = crate::types::chat_message))]
struct Message {
    role: String,
    name: Option<String>,
    #[cfg_attr(feature = "schemars", schemars(with = "crate::types::OptionalContent"))]
    content: Option<Content>,
    refusal: Option<String>,
    tool_calls: Option<Vec<Tagged<ToolCall>>>,
    function_call: Option<Object<Function>>,
    #[cfg_attr(feature = "schemars", schemars(with = "crate::types::Stored"))]
    audio: Option<Value>,
}

type Content = crate::request::Content<Tagged<Part>>;

#[derive(Clone, Debug, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
enum Part {
    Text {
        text: String,
    },
    Refusal {
        refusal: String,
    },
    ImageUrl {
        image_url: Object<ImageUrl>,
    },
    InputAudio {
        input_audio: Object<InputAudio>,
    },
    #[serde(other)]
    Unsupported,
}

#[derive(Clone, Debug, Deserialize)]
struct ImageUrl {
    url: String,
    detail: Option<String>,
}

#[derive(Clone, Debug, Deserialize)]
struct InputAudio {
    data: String,
    format: String,
}

#[apply(wire_type)]
#[serde(tag = "type", rename_all = "snake_case")]
#[cfg_attr(feature = "schemars", schemars(transform = crate::types::tool_call))]
enum ToolCall {
    Function {
        function: Object<Function>,
    },
    Custom {
        custom: Object<Custom>,
    },
    #[serde(other)]
    #[cfg_attr(feature = "schemars", schemars(skip))]
    Unsupported,
}

#[apply(wire_type)]
#[cfg_attr(feature = "schemars", schemars(inline))]
struct Function {
    name: String,
    arguments: String,
}

#[apply(wire_type)]
#[cfg_attr(feature = "schemars", schemars(inline))]
struct Custom {
    name: String,
    input: String,
}

impl TryFrom<ChatCompletions> for ProviderRequest {
    type Error = Error;

    fn try_from(body: ChatCompletions) -> Result<Self> {
        body.request(None)
    }
}

fn push(request: &mut ProviderRequest, message: Message, path: &Path<'_>) -> Result<()> {
    if message.audio.is_some() {
        return Err(path.unsupported("audio given by ID cannot be counted"));
    }
    request.message(message.role, message.name);
    if let Some(content) = message.content {
        request.content(content, Some(path), "content", push_part)?;
    }
    if let Some(refusal) = message.refusal {
        request.text(refusal);
    }
    if let Some(Object(call)) = message.function_call {
        request.openai_call(call.name, call.arguments);
    }
    for (i, Tagged(call)) in message.tool_calls.into_iter().flatten().enumerate() {
        let (name, input) = match call {
            ToolCall::Function {
                function: Object(function),
            } => (function.name, function.arguments),
            ToolCall::Custom {
                custom: Object(custom),
            } => (custom.name, custom.input),
            ToolCall::Unsupported => {
                return Err(Path::new(Some(path), "tool_calls", i)
                    .unsupported("this tool call type cannot be counted"))
            }
        };
        request.openai_call(name, input);
    }
    Ok(())
}

fn push_part(request: &mut ProviderRequest, part: Part, path: &Path<'_>) -> Result<()> {
    match part {
        Part::Text { text } | Part::Refusal { refusal: text } => request.text(text),
        Part::ImageUrl {
            image_url: Object(image_url),
        } => {
            request.image_url(Some(&image_url.url), image_url.detail.as_deref(), path)?;
        }
        Part::InputAudio {
            input_audio: Object(audio),
        } => {
            request.audio_base64(&audio.data, &audio.format, path)?;
        }
        Part::Unsupported => {
            return Err(path.unsupported("this content part type cannot be counted"))
        }
    }
    Ok(())
}
