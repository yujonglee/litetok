use serde::Deserialize;
use serde_json::Value;
use stopdividingbyfour_runtime::{Framing, ImageDetail, ToolChoice};

use crate::{
    json::{Object, Tagged},
    request::{Path, IMAGE_NOT_INLINE},
    Error, ProviderRequest, RequestBody, Result,
};

/// An approximation, used when the model has no estimator for whole requests.
const FRAMING: Framing = Framing {
    per_message: 3,
    ..Framing::NONE
};

/// An Anthropic Messages body (`POST /v1/messages` or `/v1/messages/count_tokens`).
#[derive(Clone, Debug, Deserialize)]
#[serde(transparent)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct Messages(Object<Body>);

impl RequestBody for Messages {
    fn model(&self) -> &str {
        let Self(Object(body)) = self;
        &body.model
    }
}

#[derive(Clone, Debug, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type), specta(inline))]
struct Body {
    model: String,
    #[cfg_attr(feature = "specta", specta(inline, type = crate::types::OptionalContent))]
    system: Option<Content>,
    messages: Vec<Object<Message>>,
    tools: Option<Vec<Value>>,
    #[cfg_attr(feature = "specta", specta(inline, type = crate::types::Choice))]
    tool_choice: Option<Value>,
    #[cfg_attr(feature = "specta", specta(type = crate::types::Settings))]
    thinking: Option<Value>,
    #[cfg_attr(feature = "specta", specta(type = crate::types::Settings))]
    output_config: Option<Value>,
}

#[derive(Clone, Debug, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type), specta(inline))]
struct Message {
    role: String,
    #[cfg_attr(feature = "specta", specta(inline, type = crate::types::Content))]
    content: Content,
}

type Content = crate::request::Content<Tagged<Block>>;

#[derive(Clone, Debug, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
enum Block {
    Text {
        text: String,
    },
    Thinking {
        thinking: String,
    },
    ToolUse {
        name: String,
        input: Option<Value>,
    },
    ToolResult {
        content: Option<Content>,
    },
    Image {
        source: Tagged<ImageSource>,
    },
    #[serde(other)]
    Unsupported,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
enum ImageSource {
    Base64 {
        data: String,
    },
    #[serde(other)]
    Remote,
}

impl TryFrom<Messages> for ProviderRequest {
    type Error = Error;

    fn try_from(Messages(Object(body)): Messages) -> Result<Self> {
        let mut request = Self::new(body.model, FRAMING);
        if body.thinking.is_some() || body.output_config.is_some() {
            request.uses_settings();
        }
        if let Some(system) = body.system {
            request.system();
            request.content(system, None, "system", push_part)?;
        }
        request.tools(body.tools, "tools")?;
        if let Some(choice) = body.tool_choice {
            match choice["type"].as_str() {
                Some("any") => request.tool_choice(ToolChoice::Any),
                Some("tool") => request.tool_choice(ToolChoice::Tool),
                Some("auto") if choice["disable_parallel_tool_use"] == true => {
                    request.tool_choice(ToolChoice::Serial);
                }
                _ => {}
            }
        }
        for (i, Object(message)) in body.messages.into_iter().enumerate() {
            let path = Path::new(None, "messages", i);
            request.message(message.role, None);
            request.content(message.content, Some(&path), "content", push_part)?;
        }
        Ok(request)
    }
}

fn push_part(request: &mut ProviderRequest, block: Block, path: &Path<'_>) -> Result<()> {
    match block {
        Block::Text { text } | Block::Thinking { thinking: text } => request.text(text),
        Block::ToolUse { name, input } => {
            let inputs = input.as_ref().and_then(Value::as_object);
            request.tool_call(inputs.map_or(0, |inputs| inputs.len()));
            request.text(name);
            if let Some(input) = input {
                request.json(&input);
            }
        }
        Block::ToolResult { content } => {
            if let Some(content) = content {
                request.content(content, Some(path), "content", push_part)?;
            }
        }
        Block::Image {
            source: Tagged(ImageSource::Base64 { data }),
        } => request.image_base64(&data, ImageDetail::Auto, path)?,
        Block::Image {
            source: Tagged(ImageSource::Remote),
        } => return Err(path.unsupported(IMAGE_NOT_INLINE)),
        Block::Unsupported => {
            return Err(path.unsupported("this content block type cannot be counted"))
        }
    }
    Ok(())
}
