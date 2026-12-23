use std::collections::BTreeMap;

use serde::{de::IgnoredAny, Deserialize};
use stopdividingbyfour_runtime::{
    gemini_framing, GeminiFraming, GeminiRole, RequestEstimate, TextTokenizer, TokenBreakdown,
};

use crate::{json::Object, ChatMessage, Error, Result};

/// A text-only Gemini GenerateContent body or its countTokens envelope.
/// The model ID comes from the URL, independently of the JSON body.
#[derive(Debug, Deserialize)]
#[serde(transparent)]
pub struct GenerateContent(Payload);

// ProtoJSON treats null as unset. Unit fields accept only null or omission,
// so populated alternatives and unknown fields still fail deserialization.
#[derive(Debug, Deserialize)]
#[serde(untagged, deny_unknown_fields)]
enum Payload {
    Wrapped {
        #[serde(rename = "generateContentRequest", alias = "generate_content_request")]
        request: Object<Body>,
        #[serde(default, rename = "contents")]
        _contents: (),
    },
    Direct(Object<Body>),
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Body {
    #[serde(
        default,
        rename = "generateContentRequest",
        alias = "generate_content_request"
    )]
    _request: (),
    #[serde(default, rename = "tools")]
    _tools: (),
    model: Option<String>,
    #[serde(alias = "generation_config")]
    generation_config: Option<BTreeMap<String, Option<IgnoredAny>>>,
    #[serde(alias = "system_instruction")]
    system_instruction: Option<Object<Content>>,
    contents: Vec<Object<Content>>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Content {
    role: Option<GeminiRole>,
    parts: Vec<Object<TextPart>>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct TextPart {
    text: String,
    #[serde(default, rename = "inlineData", alias = "inline_data")]
    _inline_data: (),
}

impl GenerateContent {
    /// Convert native chat turns into one optional system instruction and Gemini contents.
    pub fn from_messages(messages: Vec<ChatMessage>) -> Result<Self> {
        let mut system = Vec::new();
        let mut contents = Vec::new();
        for (index, message) in messages.into_iter().enumerate() {
            if message.name.is_some() {
                return Err(Error::Unsupported {
                    path: format!("messages[{index}].name"),
                    reason: "Gemini text turns have no name",
                });
            }
            let part = Object(TextPart {
                text: message.content,
                _inline_data: (),
            });
            let role =
                match message.role.as_str() {
                    "system" if contents.is_empty() => {
                        system.push(part);
                        continue;
                    }
                    "user" => GeminiRole::User,
                    "assistant" | "model" => GeminiRole::Model,
                    _ => return Err(Error::Unsupported {
                        path: format!("messages[{index}].role"),
                        reason:
                            "expected leading system instructions followed by user or model turns",
                    }),
                };
            contents.push(Object(Content {
                role: Some(role),
                parts: vec![part],
            }));
        }
        Ok(Self(Payload::Direct(Object(Body {
            _request: (),
            _tools: (),
            model: None,
            generation_config: None,
            system_instruction: (!system.is_empty()).then_some(Object(Content {
                role: None,
                parts: system,
            })),
            contents,
        }))))
    }

    /// Count each text part independently. Role labels are accounted for in the frame.
    pub fn estimate(&self, model: &str) -> Result<RequestEstimate> {
        let frame = gemini_framing(model).ok_or_else(|| Error::Unsupported {
            path: "model".into(),
            reason: "missing Gemini framing for this model",
        })?;
        let (tokenizer, _) = stopdividingbyfour_runtime::text_estimator(model)?;
        self.estimate_with(model, frame, tokenizer)
    }

    /// Use the role table and raw weights selected by the caller's catalog.
    pub fn estimate_with(
        &self,
        model: &str,
        frame: GeminiFraming,
        tokenizer: TextTokenizer,
    ) -> Result<RequestEstimate> {
        let Object(body) = match &self.0 {
            Payload::Wrapped { request, .. } | Payload::Direct(request) => request,
        };
        if let Some(name) = &body.model {
            if name.strip_prefix("models/").unwrap_or(name) != model {
                return Err(Error::Unsupported {
                    path: "model".into(),
                    reason: "the model must match the request URL",
                });
            }
        }
        // Even responseMimeType alone can add instructions on Gemini 4.
        for (field, value) in body.generation_config.iter().flatten() {
            if value.is_none() {
                continue;
            }
            match field.as_str() {
                "temperature" | "maxOutputTokens" | "max_output_tokens" | "topP" | "top_p"
                | "topK" | "top_k" | "stopSequences" | "stop_sequences" | "seed"
                | "candidateCount" | "candidate_count" | "presencePenalty" | "presence_penalty"
                | "frequencyPenalty" | "frequency_penalty" => {}
                _ => {
                    return Err(Error::Unsupported {
                        path: format!("generationConfig.{field}"),
                        reason: "use Gemini countTokens passthrough to count this setting",
                    })
                }
            }
        }
        let roles = body
            .contents
            .iter()
            .map(|Object(turn)| turn.role.unwrap_or(GeminiRole::User));
        let overhead = frame
            .overhead(roles, body.system_instruction.is_some())
            .ok_or_else(|| Error::Unsupported {
                path: "contents".into(),
                reason: "expected at least one turn",
            })?;
        let mut text = 0usize;
        let contents = body.system_instruction.iter().chain(&body.contents);
        for Object(content) in contents {
            if content.parts.is_empty() {
                return Err(Error::Unsupported {
                    path: "parts".into(),
                    reason: "expected at least one text part",
                });
            }
            for Object(part) in &content.parts {
                let count = tokenizer
                    .try_count_estimate_bytes(part.text.as_bytes())
                    .map_err(|_| Error::TextTooLong)?;
                text = text.checked_add(count).ok_or(Error::TextTooLong)?;
            }
        }
        Ok(RequestEstimate {
            tokens: TokenBreakdown {
                text,
                overhead,
                ..TokenBreakdown::default()
            },
            calibrated: false,
        })
    }
}
