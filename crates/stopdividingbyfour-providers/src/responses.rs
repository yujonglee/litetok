use serde::{Deserialize, Deserializer};
use serde_json::{Map, Value};
use stopdividingbyfour_runtime::RequestFrame;

use crate::{
    json::{tagged, Object, Tagged},
    request::Path,
    Error, ProviderRequest, RequestBody, Result,
};

/// An OpenAI or Mistral Responses body (`POST /v1/responses` or `/v1/responses/input_tokens`).
#[derive(Clone, Debug, Deserialize)]
#[serde(transparent)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct Responses(Object<Body>);

impl RequestBody for Responses {
    fn model(&self) -> &str {
        let Self(Object(body)) = self;
        &body.model
    }

    fn into_request(self, frame: RequestFrame) -> Result<ProviderRequest> {
        self.request(Some(frame))
    }
}

impl Responses {
    fn request(self, frame: Option<RequestFrame>) -> Result<ProviderRequest> {
        let Self(Object(body)) = self;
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

        let mut request = ProviderRequest::chat(body.model, frame);
        if let Some(instructions) = body.instructions {
            request.message("developer", None);
            request.text(instructions);
        }
        request.tools(body.tools, "tools")?;
        request.openai_choice(body.tool_choice, body.parallel_tool_calls);
        request.openai_settings(
            body.text.as_ref().map(|text| &text["format"]),
            body.reasoning
                .filter(|value| !value.as_object().is_some_and(Map::is_empty)),
        );
        match body.input {
            None => {}
            Some(Input::Text(text)) => {
                request.message("user", None);
                request.text(text);
            }
            Some(Input::Items(items)) => {
                for (i, InputItem(item)) in items.into_iter().enumerate() {
                    push(&mut request, item, &Path::new(None, "input", i))?;
                }
            }
        }
        Ok(request)
    }
}

#[derive(Clone, Debug, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type), specta(inline))]
struct Body {
    model: String,
    input: Option<Input>,
    instructions: Option<String>,
    tools: Option<Vec<Value>>,
    #[cfg_attr(feature = "specta", specta(inline, type = crate::types::Choice))]
    tool_choice: Option<Value>,
    #[cfg_attr(feature = "specta", specta(type = crate::types::Parallel))]
    parallel_tool_calls: Option<Value>,
    #[cfg_attr(feature = "specta", specta(type = crate::types::Settings))]
    text: Option<Value>,
    #[cfg_attr(feature = "specta", specta(type = crate::types::Settings))]
    reasoning: Option<Value>,
    #[cfg_attr(feature = "specta", specta(optional, type = crate::types::Stored))]
    previous_response_id: Option<String>,
    #[cfg_attr(feature = "specta", specta(optional, type = crate::types::Stored))]
    conversation: Option<Value>,
    #[cfg_attr(feature = "specta", specta(optional, type = crate::types::Stored))]
    prompt: Option<Value>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(untagged)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
enum Input {
    Text(String),
    Items(Vec<InputItem>),
}

#[derive(Clone, Debug)]
#[cfg_attr(feature = "specta", derive(specta::Type), specta(inline))]
struct InputItem(TypedItem);

impl<'de> Deserialize<'de> for InputItem {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let mut item = Map::deserialize(deserializer)?;
        if item.get("type").is_none_or(Value::is_null) {
            item.insert("type".to_owned(), "message".into());
        }
        tagged(item).map(Self)
    }
}

/// A message, tool call or tool result in the input to Responses.
#[derive(Clone, Debug, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
#[cfg_attr(
    feature = "specta",
    derive(specta::Type),
    specta(rename = "ResponseItem")
)]
enum TypedItem {
    Message(Message),
    FunctionCall {
        name: String,
        arguments: String,
    },
    #[cfg_attr(feature = "specta", specta(inline))]
    FunctionCallOutput {
        #[cfg_attr(feature = "specta", specta(type = crate::types::Content))]
        output: Content,
    },
    CustomToolCall {
        name: String,
        input: String,
    },
    #[cfg_attr(feature = "specta", specta(inline))]
    CustomToolCallOutput {
        #[cfg_attr(feature = "specta", specta(type = crate::types::Content))]
        output: Content,
    },
    #[serde(other)]
    #[cfg_attr(feature = "specta", specta(skip))]
    Unsupported,
}

#[derive(Clone, Debug, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type), specta(inline))]
struct Message {
    role: String,
    #[cfg_attr(feature = "specta", specta(inline, type = crate::types::OptionalContent))]
    content: Option<Content>,
}

type Content = crate::request::Content<Tagged<Part>>;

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
        body.request(None)
    }
}

fn push(request: &mut ProviderRequest, item: TypedItem, path: &Path<'_>) -> Result<()> {
    match item {
        TypedItem::Message(message) => {
            request.message(message.role, None);
            if let Some(content) = message.content {
                request.content(content, Some(path), "content", push_part)?;
            }
        }
        TypedItem::FunctionCall {
            name,
            arguments: input,
        }
        | TypedItem::CustomToolCall { name, input } => {
            request.response_call(name, input);
        }
        TypedItem::FunctionCallOutput { output } | TypedItem::CustomToolCallOutput { output } => {
            request.message("tool", None);
            request.content(output, Some(path), "output", push_part)?;
        }
        TypedItem::Unsupported => {
            return Err(path.unsupported("this input item type cannot be counted"))
        }
    }
    Ok(())
}

fn push_part(request: &mut ProviderRequest, part: Part, path: &Path<'_>) -> Result<()> {
    match part {
        Part::InputText { text } | Part::Refusal { refusal: text } => request.text(text),
        Part::InputImage { image_url, detail } => {
            request.image_url(image_url.as_deref(), detail.as_deref(), path)?;
        }
        Part::Unsupported => {
            return Err(path.unsupported("this content part type cannot be counted"))
        }
    }
    Ok(())
}
