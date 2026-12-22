use serde::Deserialize;
use serde_json::Value;
use stopdividingbyfour_runtime::{Framing, ImageDetail};

use crate::{
    json::{Object, Tagged},
    request::{Path, IMAGE_NOT_INLINE},
    Error, ProviderRequest, Result,
};

/// An approximation, used when the model has no estimator for whole requests.
const FRAMING: Framing = Framing {
    per_message: 3,
    per_name: 0,
    reply: 0,
};

/// An Anthropic Messages body (`POST /v1/messages` or `/v1/messages/count_tokens`).
#[derive(Clone, Debug, Deserialize)]
pub struct Messages {
    model: String,
    system: Option<Content>,
    messages: Vec<Object<Message>>,
    tools: Option<Vec<Value>>,
    thinking: Option<Value>,
    output_config: Option<Value>,
}

#[derive(Clone, Debug, Deserialize)]
struct Message {
    role: String,
    content: Content,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(untagged)]
enum Content {
    Text(String),
    Blocks(Vec<Tagged<Block>>),
}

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

    fn try_from(body: Messages) -> Result<Self> {
        let mut request = Self::new(body.model, FRAMING);
        if body.thinking.is_some() || body.output_config.is_some() {
            request.uses_settings();
        }
        if let Some(system) = body.system {
            request.system();
            push(&mut request, system, None, "system")?;
        }
        request.tools(body.tools, "tools")?;
        for (i, Object(message)) in body.messages.into_iter().enumerate() {
            let path = Path::new(None, "messages", i);
            request.message(message.role, None);
            push(&mut request, message.content, Some(&path), "content")?;
        }
        Ok(request)
    }
}

fn push(
    request: &mut ProviderRequest,
    content: Content,
    parent: Option<&Path<'_>>,
    field: &'static str,
) -> Result<()> {
    let blocks = match content {
        Content::Text(text) => {
            request.text(text);
            return Ok(());
        }
        Content::Blocks(blocks) => blocks,
    };
    for (i, Tagged(block)) in blocks.into_iter().enumerate() {
        let path = Path::new(parent, field, i);
        match block {
            Block::Text { text } | Block::Thinking { thinking: text } => request.text(text),
            Block::ToolUse { name, input } => {
                request.text(name);
                if let Some(input) = input {
                    request.json(&input);
                }
            }
            Block::ToolResult { content } => {
                if let Some(content) = content {
                    push(request, content, Some(&path), "content")?;
                }
            }
            Block::Image {
                source: Tagged(ImageSource::Base64 { data }),
            } => request.image_base64(&data, ImageDetail::Auto, &path)?,
            Block::Image {
                source: Tagged(ImageSource::Remote),
            } => return Err(path.unsupported(IMAGE_NOT_INLINE)),
            Block::Unsupported => {
                return Err(path.unsupported("this content block type cannot be counted"))
            }
        }
    }
    Ok(())
}
