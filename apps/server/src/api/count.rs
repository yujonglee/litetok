use std::{borrow::Cow, sync::Arc};

use axum::{extract::State, response::Response};
use serde::{Deserialize, Serialize};
use stopdividingbyfour::{
    providers::{ChatMessage, CountInput as Input, GenerateContent, JsonObject},
    Message,
};
use tokio::sync::OwnedSemaphorePermit;

use crate::{
    api::{
        extract::{NativeFormat, RequestPermit, TimedJson},
        json_with_metadata,
    },
    engines::{
        api::ApiCounter, estimate::EstimateCounter, run_count, CountResult, Counter, Mode,
        Selection, Selector, TextInput,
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

#[derive(Serialize)]
pub(super) struct CountResponse {
    #[serde(flatten)]
    pub(super) result: CountResult,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) estimator: Option<std::borrow::Cow<'static, str>>,
    pub(super) fallback: Option<&'static str>,
}

async fn count(
    app: &App,
    selector: Selector<'_>,
    mode: Mode,
    input: Input,
    permit: OwnedSemaphorePermit,
) -> Result<CountResponse, ApiError> {
    let selection = app.select(selector, mode).await?;
    let input = match (selector, input) {
        (Selector::Model(model), Input::Messages(messages))
            if selection.uses_gemini_messages(model, mode) =>
        {
            let body = GenerateContent::from_messages(messages)
                .map_err(|err| ApiError::UnsupportedContent(err.to_string().into()))?;
            return super::gemini::estimate(app, model.to_owned(), &selection, body, permit).await;
        }
        (_, input) => input,
    };
    if let (Selector::Model(model), Selection::Bound(resolved)) = (selector, &selection) {
        if let Some(counter) = ApiCounter::resolve(app, resolved, model, mode)
            .filter(|api| matches!(input, Input::Texts(_)) || api.supports_messages())
        {
            return Ok(CountResponse {
                result: count_with_api(counter, &input, permit).await?,
                estimator: None,
                fallback: None,
            });
        }
    }
    let (kind, frame) = match &input {
        Input::Messages(_) => (
            TextInput::Conversation,
            stopdividingbyfour::RequestFrame::from_spec(selection.spec()),
        ),
        Input::Texts(_) => (TextInput::Raw, Default::default()),
    };
    let (tokenizer, counter, fallback) = selection
        .counter(&app.hf_cache, selector, mode, kind)
        .await?;
    let estimator = match &counter {
        Counter::Estimate(EstimateCounter::Tokenizer(t)) => Some(t.estimator().as_str().into()),
        Counter::Estimate(EstimateCounter::Request(model)) => model
            .request_model()
            .map(|m| m.estimator.id.as_str().to_owned().into()),
        _ => None,
    };
    Ok(CountResponse {
        result: run_count(tokenizer, counter, frame, input, permit).await?,
        estimator,
        fallback: fallback.map(|reason| reason.as_str()),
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
    TimedJson(JsonObject(body), _): TimedJson<JsonObject<CountRequest>, NativeFormat>,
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
