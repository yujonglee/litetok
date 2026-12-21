use std::sync::Arc;

use axum::{
    extract::{Request, State},
    response::Response,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use stopdividingbyfour::Framing;

use crate::{
    api::{json_with_metadata, parse_mode_override, push_json_value, read_json, TextBatch},
    engine::{resolve_counter, run_count, Selector},
    error::{ApiError, ErrorFormat, FormattedError},
    App,
};

#[derive(Deserialize)]
struct OpenAiCountRequest {
    model: String,
    input: Option<OpenAiInput>,
    instructions: Option<String>,
    tools: Option<Vec<Value>>,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum OpenAiInput {
    Text(String),
    Items(Vec<OpenAiInputItem>),
}

#[derive(Deserialize)]
#[serde(untagged)]
enum OpenAiInputItem {
    Typed(TypedOpenAiItem),
    EasyMessage(EasyOpenAiMessage),
}

#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
enum TypedOpenAiItem {
    Message {
        role: String,
        #[serde(default)]
        content: Option<OpenAiContent>,
    },
    FunctionCall {
        #[serde(default)]
        name: Option<String>,
        #[serde(default)]
        arguments: Option<String>,
    },
    FunctionCallOutput {
        #[serde(default)]
        output: Option<String>,
    },
    #[serde(other)]
    Unsupported,
}

#[derive(Deserialize)]
struct EasyOpenAiMessage {
    role: String,
    #[serde(default)]
    content: Option<OpenAiContent>,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum OpenAiContent {
    Text(String),
    Parts(Vec<OpenAiContentPart>),
}

#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
enum OpenAiContentPart {
    InputText {
        text: String,
    },
    OutputText {
        text: String,
    },
    Text {
        text: String,
    },
    InputImage {},
    InputFile {},
    #[serde(other)]
    Unsupported,
}

#[derive(Serialize)]
struct OpenAiCountResponse {
    object: &'static str,
    input_tokens: usize,
}

pub async fn handler(
    State(app): State<Arc<App>>,
    request: Request,
) -> Result<Response, FormattedError> {
    let mode = parse_mode_override(request.uri().query(), request.headers())
        .map_err(|err| err.format(ErrorFormat::OpenAi))?;
    let (body, permit) =
        read_json::<OpenAiCountRequest>(&app, request, ErrorFormat::OpenAi).await?;

    let batch = build_batch(body.input, body.instructions, body.tools)
        .map_err(|err| err.format(ErrorFormat::OpenAi))?;

    let (tokenizer, counter) =
        resolve_counter(&app.catalog, &app.cache, Selector::Model(&body.model), mode)
            .await
            .map_err(|err| err.format(ErrorFormat::OpenAi))?;
    let result = run_count(tokenizer, counter, batch, permit)
        .await
        .map_err(|err| err.format(ErrorFormat::OpenAi))?;

    let response = OpenAiCountResponse {
        object: "response.input_tokens",
        input_tokens: result.count,
    };
    Ok(json_with_metadata(response, &result))
}

fn build_batch(
    input: Option<OpenAiInput>,
    instructions: Option<String>,
    tools: Option<Vec<Value>>,
) -> Result<TextBatch, ApiError> {
    let mut batch = TextBatch::new();
    let mut message_count = 0usize;

    if let Some(instructions) = instructions {
        batch.push("developer".into());
        batch.push(instructions);
        message_count += 1;
    }

    if let Some(tools) = tools {
        for tool in &tools {
            push_json_value(&mut batch, tool)?;
        }
    }

    match input {
        None => {}
        Some(OpenAiInput::Text(text)) => {
            batch.push(text);
        }
        Some(OpenAiInput::Items(items)) => {
            for item in items {
                match item {
                    OpenAiInputItem::EasyMessage(EasyOpenAiMessage { role, content })
                    | OpenAiInputItem::Typed(TypedOpenAiItem::Message { role, content }) => {
                        batch.push(role);
                        if let Some(content) = content {
                            push_content(&mut batch, content)?;
                        }
                        message_count += 1;
                    }
                    OpenAiInputItem::Typed(TypedOpenAiItem::FunctionCall { name, arguments }) => {
                        if let Some(name) = name {
                            batch.push(name);
                        }
                        if let Some(arguments) = arguments {
                            batch.push(arguments);
                        }
                        message_count += 1;
                    }
                    OpenAiInputItem::Typed(TypedOpenAiItem::FunctionCallOutput { output }) => {
                        if let Some(output) = output {
                            batch.push(output);
                        }
                        message_count += 1;
                    }
                    OpenAiInputItem::Typed(TypedOpenAiItem::Unsupported) => {
                        return Err(ApiError::UnsupportedContent(
                            "unsupported input item type for text-only token counting",
                        ));
                    }
                }
            }
        }
    }

    if message_count > 0 {
        batch.add_chat_framing(Framing::OPENAI, message_count, 0);
    }

    Ok(batch)
}

fn push_content(batch: &mut TextBatch, content: OpenAiContent) -> Result<(), ApiError> {
    match content {
        OpenAiContent::Text(text) => {
            batch.push(text);
            Ok(())
        }
        OpenAiContent::Parts(parts) => {
            for part in parts {
                match part {
                    OpenAiContentPart::InputText { text }
                    | OpenAiContentPart::OutputText { text }
                    | OpenAiContentPart::Text { text } => batch.push(text),
                    OpenAiContentPart::InputImage {} | OpenAiContentPart::InputFile {} => {
                        return Err(ApiError::UnsupportedContent(
                            "image and file inputs are not supported by text-only tokenizers",
                        ));
                    }
                    OpenAiContentPart::Unsupported => {
                        return Err(ApiError::UnsupportedContent(
                            "unsupported content part type for text-only token counting",
                        ));
                    }
                }
            }
            Ok(())
        }
    }
}
