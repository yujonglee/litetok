use serde::Deserialize;
use serde_json::Value;
use stopdividingbyfour_runtime::RequestFrame;

use crate::{
    json::{Object, Tagged},
    request::Path,
    Error, ProviderRequest, RequestBody, Result,
};

/// An OpenAI Chat Completions body (`POST /v1/chat/completions`).
#[derive(Clone, Debug, Deserialize)]
#[serde(transparent)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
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
        request.openai_settings(body.response_format.as_ref(), body.reasoning_effort);
        for (i, Object(message)) in body.messages.into_iter().enumerate() {
            push(&mut request, message, &Path::new(None, "messages", i))?;
        }
        Ok(request)
    }
}

#[derive(Clone, Debug, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type), specta(inline))]
struct Body {
    model: String,
    messages: Vec<Object<Message>>,
    tools: Option<Vec<Value>>,
    #[cfg_attr(feature = "specta", specta(inline, type = crate::types::Choice))]
    tool_choice: Option<Value>,
    #[cfg_attr(feature = "specta", specta(type = crate::types::Parallel))]
    parallel_tool_calls: Option<Value>,
    #[cfg_attr(feature = "specta", specta(type = crate::types::Settings))]
    response_format: Option<Value>,
    #[cfg_attr(feature = "specta", specta(type = crate::types::Effort))]
    reasoning_effort: Option<Value>,
    functions: Option<Vec<Value>>,
}

/// A message in a Chat Completions request.
#[derive(Clone, Debug, Deserialize)]
#[cfg_attr(
    feature = "specta",
    derive(specta::Type),
    specta(rename = "ChatMessage")
)]
struct Message {
    role: String,
    name: Option<String>,
    #[cfg_attr(feature = "specta", specta(inline, type = crate::types::OptionalContent))]
    content: Option<Content>,
    refusal: Option<String>,
    tool_calls: Option<Vec<Tagged<ToolCall>>>,
    function_call: Option<Object<Function>>,
    #[cfg_attr(feature = "specta", specta(optional, type = crate::types::Stored))]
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

#[derive(Clone, Debug, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
#[cfg_attr(feature = "specta", derive(specta::Type))]
enum ToolCall {
    Function {
        function: Object<Function>,
    },
    Custom {
        custom: Object<Custom>,
    },
    #[serde(other)]
    #[cfg_attr(feature = "specta", specta(skip))]
    Unsupported,
}

#[derive(Clone, Debug, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type), specta(inline))]
struct Function {
    name: String,
    arguments: String,
}

#[derive(Clone, Debug, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type), specta(inline))]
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
