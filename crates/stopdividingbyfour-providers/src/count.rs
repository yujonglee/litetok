//! Native counting inputs and hosted request bodies. Transport and credentials belong to the caller.

use serde::Deserialize;
use serde_json::json;
use stopdividingbyfour_runtime::{
    AudioCounter, ContentPart, CountProvider, Framing, ImageCounter, Item, Message, ModelSpec,
    Request,
};

use crate::json::Object;

/// A simple text turn from the native counting API.
#[derive(Debug)]
pub struct ChatMessage {
    pub role: String,
    pub content: String,
    pub name: Option<String>,
}

impl ChatMessage {
    fn as_message(&self) -> Message<'_> {
        Message {
            role: &self.role,
            name: self.name.as_deref(),
            content: &self.content,
        }
    }
}

/// Independent raw texts or one conversation in the generic chat format.
pub enum CountInput {
    Texts(Vec<String>),
    Messages(Vec<ChatMessage>),
}

impl Request for CountInput {
    fn raw_texts(&self) -> Option<&[String]> {
        match self {
            Self::Texts(texts) => Some(texts),
            Self::Messages(_) => None,
        }
    }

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
                Message::visit_all(messages.iter().map(ChatMessage::as_message), false, each);
            }
        }
    }

    fn visit_joint(&self, each: &mut dyn FnMut(Item<'_>)) {
        match self {
            Self::Texts(_) => self.visit(each),
            Self::Messages(messages) => {
                Message::visit_all(messages.iter().map(ChatMessage::as_message), true, each);
            }
        }
    }
}

impl<'de> Deserialize<'de> for ChatMessage {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        #[derive(Deserialize)]
        #[serde(deny_unknown_fields)]
        struct Fields {
            role: String,
            content: String,
            name: Option<String>,
        }

        let Object(fields) = Object::<Fields>::deserialize(deserializer)?;
        Ok(Self {
            role: fields.role,
            content: fields.content,
            name: fields.name,
        })
    }
}

/// Wrap one raw text exactly as in the single-user calibration probes.
/// Subtract the model's measured single-user overhead from the returned count.
pub fn count_text_body(provider: CountProvider, model: &str, text: &str) -> Vec<u8> {
    let body = match provider {
        CountProvider::Gemini => json!({
            "contents": [{"role": "user", "parts": [{"text": text}]}]
        }),
        CountProvider::OpenAi | CountProvider::Mistral => json!({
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
        CountProvider::OpenAi | CountProvider::Mistral => {
            json!({"model": model, "input": list(messages)})
        }
        CountProvider::Gemini => return None,
        CountProvider::Anthropic => {
            let system_count = Message::leading_system_count(messages.iter().copied());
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

/// Count media independently of the text engine, rejecting unsupported parts.
pub fn media_tokens(request: &impl Request, spec: &ModelSpec) -> Result<usize, &'static str> {
    let images = spec
        .image()
        .and_then(|name| ImageCounter::from_name(name).ok());
    let audio = spec
        .audio()
        .and_then(|name| AudioCounter::from_name(name).ok());
    let mut total = Ok(0usize);
    request.visit(&mut |item| {
        let Ok(count) = total else { return };
        let tokens = match item {
            Item::Part(ContentPart::Image(input)) => images
                .map(|counter| counter.count(input))
                .ok_or("images cannot be counted for this model"),
            Item::Part(ContentPart::Audio(input)) => audio
                .map(|counter| counter.count(input))
                .ok_or("audio cannot be counted for this model"),
            Item::Part(ContentPart::Video(_)) => Err("video cannot be counted for this model"),
            Item::Part(ContentPart::Text(_))
            | Item::System
            | Item::Message { .. }
            | Item::FunctionField { .. }
            | Item::Tool(_)
            | Item::ToolChoice(_)
            | Item::ToolCall { .. } => return,
        };
        total = tokens.map(|n| count.saturating_add(n));
    });
    total
}

#[cfg(test)]
mod tests {
    use super::*;
    use stopdividingbyfour_runtime::VideoInput;

    #[test]
    fn video_rejects_the_entire_request() {
        struct WithVideo;
        impl Request for WithVideo {
            fn framing(&self) -> Framing {
                Framing::NONE
            }

            fn visit(&self, each: &mut dyn FnMut(Item<'_>)) {
                each(Item::Part(ContentPart::Video(VideoInput::from_secs(1))));
                each(Item::Part(ContentPart::Text("describe this clip")));
            }
        }
        assert!(matches!(
            media_tokens(&WithVideo, &ModelSpec::default()),
            Err(message) if message.contains("video")
        ));
    }
}
