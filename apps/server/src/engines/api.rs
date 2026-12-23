use std::{collections::BTreeMap, sync::Arc};

use axum::body::Bytes;
use serde::Deserialize;
use serde_json::{json, value::RawValue, Value};
use stopdividingbyfour_registry::{CountApi, CountProvider};
use strum::{IntoStaticStr, VariantArray};
use tokio::sync::OwnedSemaphorePermit;

use super::{has_local_counter, CountResult, EngineKind, Mode, ResolvedMode};
use crate::{
    error::ApiError,
    upstream::{self, AnthropicHeaders},
    App, UpstreamConfig,
};

/// Each text is its own request to the provider.
const MAX_TEXTS: usize = 32;

/// Fields that change how a reply is generated and not what is counted. The counting endpoints
/// accept a subset of the fields of the generation endpoints.
#[derive(Clone, Copy, IntoStaticStr, VariantArray)]
#[strum(serialize_all = "snake_case", const_into_str)]
enum GenerationField {
    Background,
    Include,
    InferenceGeo,
    MaxOutputTokens,
    MaxTokens,
    MaxToolCalls,
    Metadata,
    PromptCacheKey,
    PromptCacheRetention,
    SafetyIdentifier,
    ServiceTier,
    StopSequences,
    Store,
    Stream,
    StreamOptions,
    Temperature,
    TopK,
    TopLogprobs,
    TopP,
    User,
}

impl GenerationField {
    fn contains(name: &str) -> bool {
        Self::VARIANTS.iter().any(|field| field.into_str() == name)
    }
}

pub struct Message<'a> {
    pub role: &'a str,
    pub content: &'a str,
}

fn gemini_body(model: &str, messages: &[Message<'_>]) -> Result<Value, ApiError> {
    let (system, turns) =
        messages.split_at(messages.iter().take_while(|m| m.role == "system").count());
    if turns.is_empty() {
        return Err(ApiError::InvalidRequest(
            "Gemini requires at least one conversation turn".into(),
        ));
    }
    let mut contents = Vec::with_capacity(turns.len());
    for turn in turns {
        let role = match turn.role {
            "user" => "user",
            "assistant" | "model" => "model",
            _ => return Err(ApiError::UnsupportedContent(
                "Gemini accepts leading system messages followed by user and assistant or model turns".into(),
            )),
        };
        contents.push(json!({"role": role, "parts": [{"text": turn.content}]}));
    }
    if system.is_empty() {
        return Ok(json!({"contents": contents}));
    }
    let parts: Vec<_> = system.iter().map(|m| json!({"text": m.content})).collect();
    Ok(json!({"generateContentRequest": {
        "model": format!("models/{model}"),
        "systemInstruction": {"parts": parts},
        "contents": contents,
    }}))
}

/// The provider endpoint to use for a model that nothing local can count.
pub struct ApiCounter<'a> {
    model: &'a str,
    tokenizer: String,
    api: CountApi,
    upstream: &'a UpstreamConfig,
}

impl<'a> ApiCounter<'a> {
    pub fn resolve(
        app: &'a App,
        resolved: &super::ResolvedModel,
        model: &'a str,
        mode: Mode,
    ) -> Option<Self> {
        if !app.count_api_fallback || mode != Mode::Auto {
            return None;
        }
        let api = resolved.api?;
        let upstream = match api.provider {
            CountProvider::OpenAi => app.upstreams.openai.as_ref(),
            CountProvider::Anthropic => app.upstreams.anthropic.as_ref(),
            CountProvider::Gemini => app.upstreams.gemini.as_ref(),
        }?;
        if has_local_counter(resolved, model) {
            return None;
        }
        Some(Self {
            model,
            tokenizer: resolved.tokenizer.clone(),
            api,
            upstream,
        })
    }

    /// Counts a request body in the provider's own format.
    pub async fn count_body(
        self,
        body: &[u8],
        headers: AnthropicHeaders,
        permit: OwnedSemaphorePermit,
    ) -> Result<CountResult, ApiError> {
        let mut fields: BTreeMap<String, &RawValue> =
            serde_json::from_slice(body).map_err(|_| ApiError::Internal)?;
        fields.retain(|name, _| !GenerationField::contains(name));
        let body = serde_json::to_vec(&fields).map_err(|_| ApiError::Internal)?;
        let count = self.send(body, headers, Arc::new(permit)).await?;
        Ok(self.result(count))
    }

    /// Counts independent texts, without the framing of a message.
    pub async fn count_texts(
        self,
        texts: &[String],
        permit: OwnedSemaphorePermit,
    ) -> Result<CountResult, ApiError> {
        let overhead = self
            .api
            .single_message_overhead
            .ok_or(ApiError::Uncalibrated)?;
        if texts.len() > MAX_TEXTS {
            return Err(ApiError::InvalidRequest(
                format!("provider counting accepts at most {MAX_TEXTS} texts").into(),
            ));
        }
        let permit = Arc::new(permit);
        let mut total = 0;
        for text in texts.iter().filter(|text| !text.is_empty()) {
            let message = Message {
                role: "user",
                content: text,
            };
            let body = self.body(&[message])?;
            let count = self
                .send(body, AnthropicHeaders::default(), permit.clone())
                .await?;
            total += count.saturating_sub(overhead);
        }
        Ok(self.result(total))
    }

    /// Counts one conversation, framing included.
    pub async fn count_messages(
        self,
        messages: &[Message<'_>],
        permit: OwnedSemaphorePermit,
    ) -> Result<CountResult, ApiError> {
        let body = self.body(messages)?;
        let count = self
            .send(body, AnthropicHeaders::default(), Arc::new(permit))
            .await?;
        Ok(self.result(count))
    }

    fn body(&self, messages: &[Message<'_>]) -> Result<Vec<u8>, ApiError> {
        let list = |messages: &[Message<'_>]| -> Vec<_> {
            messages
                .iter()
                .map(|message| json!({"role": message.role, "content": message.content}))
                .collect()
        };
        let body = match self.api.provider {
            CountProvider::OpenAi => json!({"model": self.model, "input": list(messages)}),
            CountProvider::Gemini => gemini_body(self.model, messages)?,
            CountProvider::Anthropic => {
                let system = messages
                    .iter()
                    .take_while(|message| message.role == "system")
                    .count();
                let (system, messages) = messages.split_at(system);
                let mut body = json!({"model": self.model, "messages": list(messages)});
                if !system.is_empty() {
                    body["system"] = system
                        .iter()
                        .map(|message| json!({"type": "text", "text": message.content}))
                        .collect();
                }
                body
            }
        };
        Ok(body.to_string().into_bytes())
    }

    async fn send(
        &self,
        body: Vec<u8>,
        headers: AnthropicHeaders,
        permit: Arc<OwnedSemaphorePermit>,
    ) -> Result<usize, ApiError> {
        #[derive(Deserialize)]
        struct Counted {
            input_tokens: usize,
        }
        #[derive(Deserialize)]
        #[serde(rename_all = "camelCase")]
        struct GeminiCount {
            total_tokens: usize,
        }
        #[derive(Deserialize)]
        struct Rejected {
            error: RejectedInner,
        }
        #[derive(Deserialize)]
        struct RejectedInner {
            message: String,
        }

        let body = Bytes::from(body);
        let reply = match self.api.provider {
            CountProvider::OpenAi => upstream::responses(self.upstream, body, permit).await,
            CountProvider::Gemini => {
                upstream::gemini(self.upstream, "v1beta", self.model, body, permit).await
            }
            CountProvider::Anthropic => {
                upstream::anthropic(self.upstream, headers, body, permit).await
            }
        }?;

        if reply.status.is_success() {
            return match self.api.provider {
                CountProvider::Gemini => serde_json::from_slice::<GeminiCount>(&reply.body)
                    .map(|counted| counted.total_tokens),
                CountProvider::Anthropic | CountProvider::OpenAi => {
                    serde_json::from_slice::<Counted>(&reply.body)
                        .map(|counted| counted.input_tokens)
                }
            }
            .map_err(|_| ApiError::ProviderUnavailable);
        }
        // Other statuses are about this server's key or the provider, not the caller's request.
        if matches!(reply.status.as_u16(), 400 | 413 | 422) {
            if let Ok(rejected) = serde_json::from_slice::<Rejected>(&reply.body) {
                return Err(ApiError::InvalidRequest(
                    format!(
                        "the provider rejected the request: {}",
                        rejected.error.message
                    )
                    .into(),
                ));
            }
        }
        eprintln!("Counting {} returned {}", self.model, reply.status);
        Err(ApiError::ProviderUnavailable)
    }

    fn result(self, count: usize) -> CountResult {
        CountResult {
            tokenizer: self.tokenizer,
            // Anthropic documents its counts as estimates.
            mode: ResolvedMode::Estimate,
            engine: EngineKind::Api,
            count,
        }
    }
}
