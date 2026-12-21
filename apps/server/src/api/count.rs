use std::{borrow::Cow, sync::Arc};

use axum::{extract::State, response::Response};
use serde::{Deserialize, Serialize};
use stopdividingbyfour::Framing;

use crate::{
    api::{
        extract::{NativeFormat, RequestPermit, TimedJson},
        json_with_metadata, TextBatch,
    },
    engines::{resolve_counter, run_count, EngineKind, Mode, ResolvedMode, Selector},
    error::{ApiError, ErrorFormat, FormattedError},
    App,
};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct CountRequest {
    model: Option<String>,
    tokenizer: Option<String>,
    #[serde(default)]
    mode: Mode,
    text: Option<String>,
    texts: Option<Vec<String>>,
    messages: Option<Vec<ChatMessage>>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ChatMessage {
    role: String,
    content: String,
    name: Option<String>,
}

#[derive(Serialize)]
struct CountResponse {
    tokenizer: String,
    mode: ResolvedMode,
    engine: EngineKind,
    count: usize,
}

pub async fn handler(
    State(app): State<Arc<App>>,
    RequestPermit(permit, _): RequestPermit<NativeFormat>,
    TimedJson(body, _): TimedJson<CountRequest, NativeFormat>,
) -> Result<Response, FormattedError> {
    let selector = match (body.model.as_deref(), body.tokenizer.as_deref()) {
        (Some(model), None) => Selector::Model(model),
        (None, Some(tokenizer)) => Selector::Tokenizer(tokenizer),
        _ => {
            return Err(ApiError::InvalidRequest(Cow::Borrowed(
                "provide exactly one of model or tokenizer",
            ))
            .format(ErrorFormat::Native));
        }
    };

    let batch = match (body.text, body.texts, body.messages) {
        (Some(text), None, None) => {
            let mut batch = TextBatch::new();
            batch.push(text);
            batch
        }
        (None, Some(texts), None) => TextBatch { texts, overhead: 0 },
        (None, None, Some(messages)) => {
            let mut batch = TextBatch::new();
            let mut named = 0;
            let count = messages.len();
            for message in messages {
                batch.push(message.role);
                batch.push(message.content);
                if let Some(name) = message.name {
                    named += 1;
                    batch.push(name);
                }
            }
            batch.add_chat_framing(Framing::OPENAI, count, named);
            batch
        }
        _ => {
            return Err(ApiError::InvalidRequest(Cow::Borrowed(
                "provide exactly one of text, texts, or messages",
            ))
            .format(ErrorFormat::Native));
        }
    };

    let (tokenizer, counter) = resolve_counter(&app.catalog, &app.hf_cache, selector, body.mode)
        .await
        .map_err(|err| err.format(ErrorFormat::Native))?;
    let result = run_count(tokenizer, counter, batch, permit)
        .await
        .map_err(|err| err.format(ErrorFormat::Native))?;

    let response = CountResponse {
        tokenizer: result.tokenizer.clone(),
        mode: result.mode,
        engine: result.engine,
        count: result.count,
    };
    Ok(json_with_metadata(response, &result))
}
