use std::{borrow::Cow, sync::Arc};

use axum::{extract::State, response::Response};
use serde::{Deserialize, Serialize};
use stopdividingbyfour::{ContentPart, Framing, Item, Request};
use tokio::sync::OwnedSemaphorePermit;

use crate::{
    api::{
        extract::{NativeFormat, RequestPermit, TimedJson},
        json_with_metadata,
    },
    engines::{
        api::{ApiCounter, Message},
        resolve_counter, run_count, CountResult, EngineKind, Mode, ResolvedMode, Selector,
    },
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

enum Input {
    Texts(Vec<String>),
    Messages(Vec<ChatMessage>),
}

impl Request for Input {
    fn framing(&self) -> Framing {
        match self {
            Self::Texts(_) => Framing::NONE,
            Self::Messages(_) => Framing::OPENAI,
        }
    }

    fn visit(&self, each: &mut dyn FnMut(Item<'_>)) {
        match self {
            Self::Texts(texts) => {
                for text in texts {
                    each(Item::Part(ContentPart::Text(text)));
                }
            }
            Self::Messages(messages) => {
                for message in messages {
                    each(Item::Message {
                        role: &message.role,
                        name: message.name.as_deref(),
                    });
                    each(Item::Part(ContentPart::Text(&message.content)));
                }
            }
        }
    }
}

#[derive(Serialize)]
struct CountResponse {
    tokenizer: String,
    mode: ResolvedMode,
    engine: EngineKind,
    count: usize,
}

async fn count(
    app: &App,
    selector: Selector<'_>,
    mode: Mode,
    input: Input,
    mut permit: OwnedSemaphorePermit,
) -> Result<CountResult, ApiError> {
    let resolved = app.resolve(selector, mode).await?;
    if let Selector::Model(model) = selector {
        permit = match ApiCounter::resolve(app, &resolved, model, mode, permit) {
            Ok(counter) => return count_with_api(counter, &input).await,
            Err(permit) => permit,
        };
    }
    let (tokenizer, counter) = resolve_counter(&resolved, &app.hf_cache, selector, mode).await?;
    run_count(tokenizer, counter, input, permit).await
}

async fn count_with_api(counter: ApiCounter<'_>, input: &Input) -> Result<CountResult, ApiError> {
    match input {
        Input::Texts(texts) => counter.count_texts(texts).await,
        Input::Messages(messages) => {
            if messages.iter().any(|message| message.name.is_some()) {
                return Err(ApiError::UnsupportedContent(Cow::Borrowed(
                    "message names cannot be counted for this model",
                )));
            }
            let messages: Vec<_> = messages
                .iter()
                .map(|message| Message {
                    role: &message.role,
                    content: &message.content,
                })
                .collect();
            counter.count_messages(&messages).await
        }
    }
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

    let input = match (body.text, body.texts, body.messages) {
        (Some(text), None, None) => Input::Texts(vec![text]),
        (None, Some(texts), None) => Input::Texts(texts),
        (None, None, Some(messages)) => Input::Messages(messages),
        _ => {
            return Err(ApiError::InvalidRequest(Cow::Borrowed(
                "provide exactly one of text, texts, or messages",
            ))
            .format(ErrorFormat::Native));
        }
    };

    let result = count(&app, selector, body.mode, input, permit)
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
