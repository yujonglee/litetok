//! Native counting inputs and hosted request bodies. Transport and credentials belong to the caller.

use serde_json::json;
use stopdividingbyfour_runtime::{ContentPart, CountProvider, Framing, Item, Message, Request};

/// A simple text turn from the native counting API.
#[derive(Debug, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ChatMessage {
    pub role: String,
    pub content: String,
    pub name: Option<String>,
}

/// Independent raw texts or one conversation in the generic chat format.
pub enum CountInput {
    Texts(Vec<String>),
    Messages(Vec<ChatMessage>),
}

impl Request for CountInput {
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

/// Wrap one raw text exactly as in the single-user calibration probes.
/// Subtract the model's measured single-user overhead from the returned count.
pub fn count_text_body(provider: CountProvider, model: &str, text: &str) -> Vec<u8> {
    let body = match provider {
        CountProvider::Gemini => json!({
            "contents": [{"role": "user", "parts": [{"text": text}]}]
        }),
        CountProvider::OpenAi => json!({
            "model": model, "input": [{"role": "user", "content": text}]
        }),
        CountProvider::Anthropic => json!({
            "model": model, "messages": [{"role": "user", "content": text}]
        }),
    };
    body.to_string().into_bytes()
}

/// A full conversation, including framing. Returns None for unsupported shapes.
pub fn count_messages_body(
    provider: CountProvider,
    model: &str,
    messages: &[Message<'_>],
) -> Option<Vec<u8>> {
    if messages.iter().any(|message| message.name.is_some()) {
        return None;
    }
    let list = |messages: &[Message<'_>]| -> Vec<_> {
        messages
            .iter()
            .map(|message| json!({"role": message.role, "content": message.content}))
            .collect()
    };
    let body = match provider {
        CountProvider::OpenAi => json!({"model": model, "input": list(messages)}),
        CountProvider::Gemini => return None,
        CountProvider::Anthropic => {
            let system_count = messages
                .iter()
                .take_while(|message| message.role == "system")
                .count();
            let (system, turns) = messages.split_at(system_count);
            let mut body = json!({"model": model, "messages": list(turns)});
            if !system.is_empty() {
                body["system"] = system
                    .iter()
                    .map(|message| json!({"type": "text", "text": message.content}))
                    .collect();
            }
            body
        }
    };
    Some(body.to_string().into_bytes())
}
