use std::{borrow::Cow, sync::Arc};

use axum::{extract::State, response::Response};
use serde::{Deserialize, Serialize};
use stopdividingbyfour::{
    fallback_text_estimator, ContentPart, Framing, Item, Message, ModelId, Request,
};
use tokio::sync::OwnedSemaphorePermit;

use crate::{
    api::{
        extract::{NativeFormat, RequestPermit, TimedJson},
        json_with_metadata,
    },
    engines::{
        api::ApiCounter, estimate::EstimateCounter, resolve_counter, run_count, CountResult,
        Counter, Mode, Selector,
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
    #[serde(flatten)]
    result: CountResult,
    #[serde(skip_serializing_if = "Option::is_none")]
    estimator: Option<std::borrow::Cow<'static, str>>,
    fallback: Option<&'static str>,
}

async fn substitute(
    tokenizer: Option<&str>,
    input: Input,
    permit: OwnedSemaphorePermit,
) -> Result<CountResponse, ApiError> {
    let (weights, reason) = fallback_text_estimator(tokenizer).ok_or(ApiError::Unsupported)?;
    let counter = Counter::Estimate(EstimateCounter::Tokenizer(weights));
    Ok(CountResponse {
        result: run_count(weights.name().to_owned(), counter, input, permit).await?,
        estimator: Some(weights.estimator().as_str().into()),
        fallback: Some(reason.as_str()),
    })
}

async fn count(
    app: &App,
    selector: Selector<'_>,
    mode: Mode,
    input: Input,
    permit: OwnedSemaphorePermit,
) -> Result<CountResponse, ApiError> {
    // Only valid model IDs can use substitute weights. Explicit tokenizer names
    // and exact requests keep their strict resolution semantics.
    let best_effort = mode != Mode::Exact
        && matches!(selector, Selector::Model(id) if ModelId::new(id).is_some());
    let resolved = match app.resolve(selector, mode).await {
        Err(ApiError::Unknown) if best_effort => return substitute(None, input, permit).await,
        Err(ApiError::Unsupported) if best_effort => {
            // The registry knows the model, but binding produced no tokenizer name.
            // Some("") selects the generic substitute and reports no_estimator.
            return substitute(Some(""), input, permit).await;
        }
        result => result?,
    };
    if let Selector::Model(model) = selector {
        if let Some(counter) = ApiCounter::resolve(app, &resolved, model, mode)
            .filter(|api| matches!(input, Input::Texts(_)) || api.supports_messages())
        {
            return Ok(CountResponse {
                result: count_with_api(counter, &input, permit).await?,
                estimator: None,
                fallback: None,
            });
        }
    }
    let (tokenizer, counter) = match resolve_counter(&resolved, &app.hf_cache, selector, mode).await
    {
        Err(ApiError::Unsupported) if best_effort => {
            return substitute(Some(&resolved.tokenizer), input, permit).await;
        }
        result => result?,
    };
    // A request fit includes its training frame. Raw text uses the SDK's substitute weights.
    if matches!(input, Input::Texts(_))
        && matches!(counter, Counter::Estimate(EstimateCounter::Request(_)))
    {
        return substitute(Some(&resolved.tokenizer), input, permit).await;
    }
    let estimator = match &counter {
        Counter::Estimate(EstimateCounter::Tokenizer(t)) => Some(t.estimator().as_str().into()),
        Counter::Estimate(EstimateCounter::Request(model)) => model
            .request_model()
            .map(|m| m.estimator.id.as_str().to_owned().into()),
        _ => None,
    };
    Ok(CountResponse {
        result: run_count(tokenizer, counter, input, permit).await?,
        estimator,
        fallback: None,
    })
}

async fn count_with_api(
    counter: ApiCounter<'_>,
    input: &Input,
    permit: OwnedSemaphorePermit,
) -> Result<CountResult, ApiError> {
    match input {
        Input::Texts(texts) => counter.count_texts(texts, permit).await,
        Input::Messages(messages) => {
            let messages: Vec<_> = messages
                .iter()
                .map(|message| Message {
                    role: &message.role,
                    name: message.name.as_deref(),
                    content: &message.content,
                })
                .collect();
            counter.count_messages(&messages, permit).await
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

    let response = count(&app, selector, body.mode, input, permit)
        .await
        .map_err(|err| err.format(ErrorFormat::Native))?;
    Ok(json_with_metadata(&response, &response.result))
}
