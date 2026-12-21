use std::sync::Arc;

use axum::{
    extract::{Request, State},
    response::Response,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::{
    api::{json_with_metadata, parse_mode_override, push_json_value, read_json, TextBatch},
    engine::{resolve_counter, run_count, Selector},
    error::{ApiError, ErrorFormat, FormattedError},
    App,
};

#[derive(Deserialize)]
struct AnthropicCountRequest {
    model: String,
    system: Option<AnthropicSystem>,
    messages: Vec<AnthropicMessage>,
    tools: Option<Vec<Value>>,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum AnthropicSystem {
    Text(String),
    Blocks(Vec<AnthropicSystemBlock>),
}

#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
enum AnthropicSystemBlock {
    Text {
        text: String,
    },
    #[serde(other)]
    Unsupported,
}

#[derive(Deserialize)]
struct AnthropicMessage {
    role: String,
    content: AnthropicContent,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum AnthropicContent {
    Text(String),
    Blocks(Vec<AnthropicContentBlock>),
}

#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
enum AnthropicContentBlock {
    Text {
        text: String,
    },
    Thinking {
        thinking: String,
    },
    ToolUse {
        name: String,
        #[serde(default)]
        input: Option<Value>,
    },
    ToolResult {
        #[serde(default)]
        content: Option<AnthropicToolResultContent>,
    },
    Image {},
    Document {},
    #[serde(other)]
    Unsupported,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum AnthropicToolResultContent {
    Text(String),
    Blocks(Vec<AnthropicContentBlock>),
}

#[derive(Serialize)]
struct AnthropicCountResponse {
    input_tokens: usize,
}

pub async fn handler(
    State(app): State<Arc<App>>,
    request: Request,
) -> Result<Response, FormattedError> {
    let mode = parse_mode_override(request.uri().query(), request.headers())
        .map_err(|err| err.format(ErrorFormat::Anthropic))?;
    let (body, permit) =
        read_json::<AnthropicCountRequest>(&app, request, ErrorFormat::Anthropic).await?;

    let batch = build_batch(body.system, body.messages, body.tools)
        .map_err(|err| err.format(ErrorFormat::Anthropic))?;

    let (tokenizer, counter) =
        resolve_counter(&app.catalog, &app.cache, Selector::Model(&body.model), mode)
            .await
            .map_err(|err| err.format(ErrorFormat::Anthropic))?;
    let result = run_count(tokenizer, counter, batch, permit)
        .await
        .map_err(|err| err.format(ErrorFormat::Anthropic))?;

    let response = AnthropicCountResponse {
        input_tokens: result.count,
    };
    Ok(json_with_metadata(response, &result))
}

fn build_batch(
    system: Option<AnthropicSystem>,
    messages: Vec<AnthropicMessage>,
    tools: Option<Vec<Value>>,
) -> Result<TextBatch, ApiError> {
    let mut batch = TextBatch::new();

    if let Some(system) = system {
        match system {
            AnthropicSystem::Text(text) => batch.push(text),
            AnthropicSystem::Blocks(blocks) => {
                for block in blocks {
                    match block {
                        AnthropicSystemBlock::Text { text } => batch.push(text),
                        AnthropicSystemBlock::Unsupported => {
                            return Err(ApiError::UnsupportedContent(
                                "unsupported system block type for text-only token counting",
                            ));
                        }
                    }
                }
            }
        }
    }

    if let Some(tools) = tools {
        for tool in &tools {
            push_json_value(&mut batch, tool)?;
        }
    }

    for message in messages {
        batch.push(message.role);
        match message.content {
            AnthropicContent::Text(text) => batch.push(text),
            AnthropicContent::Blocks(blocks) => {
                for block in blocks {
                    push_block(&mut batch, block)?;
                }
            }
        }
        // Per-message role/boundary framing overhead.
        batch.add_overhead(3);
    }

    Ok(batch)
}

fn push_block(batch: &mut TextBatch, block: AnthropicContentBlock) -> Result<(), ApiError> {
    match block {
        AnthropicContentBlock::Text { text } => {
            batch.push(text);
            Ok(())
        }
        AnthropicContentBlock::Thinking { thinking } => {
            batch.push(thinking);
            Ok(())
        }
        AnthropicContentBlock::ToolUse { name, input } => {
            batch.push(name);
            if let Some(input) = &input {
                push_json_value(batch, input)?;
            }
            Ok(())
        }
        AnthropicContentBlock::ToolResult { content } => {
            if let Some(content) = content {
                match content {
                    AnthropicToolResultContent::Text(text) => batch.push(text),
                    AnthropicToolResultContent::Blocks(blocks) => {
                        for inner in blocks {
                            push_block(batch, inner)?;
                        }
                    }
                }
            }
            Ok(())
        }
        AnthropicContentBlock::Image {} | AnthropicContentBlock::Document {} => {
            Err(ApiError::UnsupportedContent(
                "image and document blocks are not supported by text-only tokenizers",
            ))
        }
        AnthropicContentBlock::Unsupported => Err(ApiError::UnsupportedContent(
            "unsupported content block type for text-only token counting",
        )),
    }
}
