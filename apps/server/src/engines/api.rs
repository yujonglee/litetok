use std::{collections::BTreeMap, sync::Arc};

use axum::body::Bytes;
use serde::Deserialize;
use serde_json::value::RawValue;
use stopdividingbyfour::{
    providers::{count_messages_body, count_text_body},
    Message,
};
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
            CountProvider::Mistral => app.upstreams.mistral.as_ref(),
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
        if self.api.single_message_overhead.is_none() {
            return Err(ApiError::Uncalibrated);
        }
        if texts.len() > MAX_TEXTS {
            return Err(ApiError::InvalidRequest(
                format!("provider counting accepts at most {MAX_TEXTS} texts").into(),
            ));
        }
        let permit = Arc::new(permit);
        let mut total = 0;
        for text in texts.iter().filter(|text| !text.is_empty()) {
            let body = count_text_body(self.api.provider, self.model, text);
            let count = self
                .send(body, AnthropicHeaders::default(), permit.clone())
                .await?;
            total += self
                .api
                .raw_text_tokens(count)
                .ok_or(ApiError::Uncalibrated)?;
        }
        Ok(self.result(total))
    }

    pub fn supports_messages(&self) -> bool {
        matches!(
            self.api.provider,
            CountProvider::OpenAi | CountProvider::Anthropic | CountProvider::Mistral
        )
    }

    /// Counts one conversation, framing included.
    pub async fn count_messages(
        self,
        messages: &[Message<'_>],
        permit: OwnedSemaphorePermit,
    ) -> Result<CountResult, ApiError> {
        let body = count_messages_body(self.api.provider, self.model, messages).ok_or(
            ApiError::UnsupportedContent("these messages cannot be counted for this model".into()),
        )?;
        let count = self
            .send(body, AnthropicHeaders::default(), Arc::new(permit))
            .await?;
        Ok(self.result(count))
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
            CountProvider::OpenAi | CountProvider::Mistral => {
                upstream::responses(self.upstream, body, permit).await
            }
            CountProvider::Gemini => {
                upstream::gemini(self.upstream, "v1beta", self.model, body, permit).await
            }
            CountProvider::Anthropic => {
                upstream::anthropic(self.upstream, headers, body, permit).await
            }
        }?;

        let status = reply.status;
        let body = reply.buffered().await?;
        if status.is_success() {
            return match self.api.provider {
                CountProvider::Gemini => {
                    serde_json::from_slice::<GeminiCount>(&body).map(|counted| counted.total_tokens)
                }
                CountProvider::Anthropic | CountProvider::OpenAi | CountProvider::Mistral => {
                    serde_json::from_slice::<Counted>(&body).map(|counted| counted.input_tokens)
                }
            }
            .map_err(|_| ApiError::ProviderUnavailable);
        }
        // Other statuses are about this server's key or the provider, not the caller's request.
        if matches!(status.as_u16(), 400 | 413 | 422) {
            if let Ok(rejected) = serde_json::from_slice::<Rejected>(&body) {
                return Err(ApiError::InvalidRequest(
                    format!(
                        "the provider rejected the request: {}",
                        rejected.error.message
                    )
                    .into(),
                ));
            }
        }
        eprintln!("Counting {} returned {}", self.model, status);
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
