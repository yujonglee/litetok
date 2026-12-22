use serde::Deserialize;
use serde_json::Value;
use stopdividingbyfour_runtime::Framing;

use crate::{request::Path, Error, ProviderRequest, Result};

/// An OpenAI Responses body (`POST /v1/responses` or `/v1/responses/input_tokens`).
#[derive(Clone, Debug, Deserialize)]
pub struct Responses {
    model: String,
    input: Option<Input>,
    instructions: Option<String>,
    tools: Option<Vec<Value>>,
    previous_response_id: Option<String>,
    conversation: Option<Value>,
    prompt: Option<Value>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(untagged)]
enum Input {
    Text(String),
    Items(Vec<InputItem>),
}

#[derive(Clone, Debug, Deserialize)]
#[serde(untagged)]
enum InputItem {
    Typed(TypedItem),
    EasyMessage(Message),
}

#[derive(Clone, Debug, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
enum TypedItem {
    Message(Message),
    FunctionCall {
        name: String,
        arguments: String,
    },
    FunctionCallOutput {
        output: Content,
    },
    CustomToolCall {
        name: String,
        input: String,
    },
    CustomToolCallOutput {
        output: Content,
    },
    #[serde(other)]
    Unsupported,
}

#[derive(Clone, Debug, Deserialize)]
struct Message {
    role: String,
    content: Option<Content>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(untagged)]
enum Content {
    Text(String),
    Parts(Vec<Part>),
}

#[derive(Clone, Debug, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
enum Part {
    #[serde(alias = "output_text", alias = "text")]
    InputText {
        text: String,
    },
    Refusal {
        refusal: String,
    },
    InputImage {
        image_url: Option<String>,
        detail: Option<String>,
    },
    #[serde(other)]
    Unsupported,
}

impl TryFrom<Responses> for ProviderRequest {
    type Error = Error;

    fn try_from(body: Responses) -> Result<Self> {
        for (path, present) in [
            ("previous_response_id", body.previous_response_id.is_some()),
            ("conversation", body.conversation.is_some()),
            ("prompt", body.prompt.is_some()),
        ] {
            if present {
                return Err(Error::Unsupported {
                    path: path.to_owned(),
                    reason: "content stored by OpenAI cannot be counted",
                });
            }
        }

        let mut request = Self::new(body.model, Framing::OPENAI);
        if let Some(instructions) = body.instructions {
            request.message("developer", None);
            request.text(instructions);
        }
        request.tools(body.tools, "tools")?;
        match body.input {
            None => {}
            Some(Input::Text(text)) => {
                request.message("user", None);
                request.text(text);
            }
            Some(Input::Items(items)) => {
                for (i, item) in items.into_iter().enumerate() {
                    push(&mut request, item, &Path::new(None, "input", i))?;
                }
            }
        }
        Ok(request)
    }
}

fn push(request: &mut ProviderRequest, item: InputItem, path: &Path<'_>) -> Result<()> {
    match item {
        InputItem::EasyMessage(message) | InputItem::Typed(TypedItem::Message(message)) => {
            request.message(message.role, None);
            if let Some(content) = message.content {
                push_content(request, content, "content", path)?;
            }
        }
        InputItem::Typed(
            TypedItem::FunctionCall {
                name,
                arguments: input,
            }
            | TypedItem::CustomToolCall { name, input },
        ) => {
            request.message("assistant", None);
            request.text(name);
            request.text(input);
        }
        InputItem::Typed(
            TypedItem::FunctionCallOutput { output } | TypedItem::CustomToolCallOutput { output },
        ) => {
            request.message("tool", None);
            push_content(request, output, "output", path)?;
        }
        InputItem::Typed(TypedItem::Unsupported) => {
            return Err(path.unsupported("this input item type cannot be counted"))
        }
    }
    Ok(())
}

fn push_content(
    request: &mut ProviderRequest,
    content: Content,
    field: &'static str,
    path: &Path<'_>,
) -> Result<()> {
    let parts = match content {
        Content::Text(text) => {
            request.text(text);
            return Ok(());
        }
        Content::Parts(parts) => parts,
    };
    for (i, part) in parts.into_iter().enumerate() {
        let path = Path::new(Some(path), field, i);
        match part {
            Part::InputText { text } | Part::Refusal { refusal: text } => request.text(text),
            Part::InputImage { image_url, detail } => {
                request.image_url(image_url.as_deref(), detail.as_deref(), &path)?;
            }
            Part::Unsupported => {
                return Err(path.unsupported("this content part type cannot be counted"))
            }
        }
    }
    Ok(())
}
