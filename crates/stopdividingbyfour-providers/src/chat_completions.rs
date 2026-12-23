use serde::Deserialize;
use serde_json::Value;
use stopdividingbyfour_runtime::Framing;

use crate::{
    json::{Object, Tagged},
    request::Path,
    Error, ProviderRequest, RequestBody, Result,
};

/// An OpenAI Chat Completions body (`POST /v1/chat/completions`).
#[derive(Clone, Debug, Deserialize)]
#[serde(transparent)]
pub struct ChatCompletions(Object<Body>);

impl RequestBody for ChatCompletions {
    fn model(&self) -> &str {
        let Self(Object(body)) = self;
        &body.model
    }
}

#[derive(Clone, Debug, Deserialize)]
struct Body {
    model: String,
    messages: Vec<Object<Message>>,
    tools: Option<Vec<Value>>,
    functions: Option<Vec<Value>>,
}

#[derive(Clone, Debug, Deserialize)]
struct Message {
    role: String,
    name: Option<String>,
    content: Option<Content>,
    refusal: Option<String>,
    tool_calls: Option<Vec<Tagged<ToolCall>>>,
    function_call: Option<Object<Function>>,
    audio: Option<Value>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(untagged)]
enum Content {
    Text(String),
    Parts(Vec<Tagged<Part>>),
}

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
enum ToolCall {
    Function {
        function: Object<Function>,
    },
    Custom {
        custom: Object<Custom>,
    },
    #[serde(other)]
    Unsupported,
}

#[derive(Clone, Debug, Deserialize)]
struct Function {
    name: String,
    arguments: String,
}

#[derive(Clone, Debug, Deserialize)]
struct Custom {
    name: String,
    input: String,
}

impl TryFrom<ChatCompletions> for ProviderRequest {
    type Error = Error;

    fn try_from(ChatCompletions(Object(body)): ChatCompletions) -> Result<Self> {
        let mut request = Self::new(body.model, Framing::OPENAI);
        request.tools(body.tools, "tools")?;
        request.tools(body.functions, "functions")?;
        for (i, Object(message)) in body.messages.into_iter().enumerate() {
            push(&mut request, message, &Path::new(None, "messages", i))?;
        }
        Ok(request)
    }
}

fn push(request: &mut ProviderRequest, message: Message, path: &Path<'_>) -> Result<()> {
    if message.audio.is_some() {
        return Err(path.unsupported("audio given by ID cannot be counted"));
    }
    request.message(message.role, message.name);
    match message.content {
        None => {}
        Some(Content::Text(text)) => request.text(text),
        Some(Content::Parts(parts)) => {
            for (i, Tagged(part)) in parts.into_iter().enumerate() {
                let path = Path::new(Some(path), "content", i);
                match part {
                    Part::Text { text } | Part::Refusal { refusal: text } => request.text(text),
                    Part::ImageUrl {
                        image_url: Object(image_url),
                    } => {
                        request.image_url(
                            Some(&image_url.url),
                            image_url.detail.as_deref(),
                            &path,
                        )?;
                    }
                    Part::InputAudio {
                        input_audio: Object(audio),
                    } => {
                        request.audio_base64(&audio.data, &audio.format, &path)?;
                    }
                    Part::Unsupported => {
                        return Err(path.unsupported("this content part type cannot be counted"))
                    }
                }
            }
        }
    }
    if let Some(refusal) = message.refusal {
        request.text(refusal);
    }
    if let Some(Object(call)) = message.function_call {
        request.text(call.name);
        request.text(call.arguments);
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
        request.text(name);
        request.text(input);
    }
    Ok(())
}
