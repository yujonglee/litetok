use proptest::test_runner::{TestCaseError, TestCaseResult};
use serde_json::{json, Value};
use stopdividingbyfour::{providers, RequestEstimate};

const UNKNOWN: &str = "unknown-model";

// Exercise the entire published catalog once per run, including media-only
// assignments. A text request must still have a usable estimate.
pub fn catalog(replay: &impl Fn(Value) -> TestCaseResult) -> TestCaseResult {
    let snapshot = include_str!("../../../../apps/registry/public/v1/latest.json");
    let registry = providers::Registry::from_json(snapshot).unwrap();
    let data: Value = serde_json::from_str(snapshot).unwrap();
    let prefixes = data["models"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|rule| rule["prefix"] == true)
        .map(|rule| format!("{}test", rule["id"].as_str().unwrap()))
        .collect::<Vec<_>>();
    let estimator = providers::Estimator::builder()
        .registry(registry.clone())
        .build()
        .unwrap();
    for model in registry
        .ids()
        .chain(prefixes.iter().map(String::as_str))
        .chain([UNKNOWN])
    {
        for api in ["messages", "chat_completions", "responses"] {
            let key = if api == "responses" {
                "input"
            } else {
                "messages"
            };
            let body = json!({"model": model, (key): [{"role": "user", "content": "hello"}]});
            let input = body.to_string();
            let result = match api {
                "messages" => estimator.estimate_messages(&input),
                "chat_completions" => estimator.estimate_chat_completions(&input),
                _ => estimator.estimate_responses(&input),
            }
            .unwrap_or_else(|error| panic!("{api} {model}: {error}"));
            assert!(result.tokens.text > 0, "{api} {model}");
            if registry
                .model(model)
                .is_none_or(|handle| handle.request_model().is_none())
            {
                assert!(!result.calibrated, "{api} {model}");
            }
            let bundled = estimate(api, &body, replay)?;
            assert_eq!(result, bundled, "{api} {model}");
        }
    }
    Ok(())
}

pub struct Prompt {
    pub first: String,
    pub suffix: String,
    pub turns: Vec<(String, String)>,
    pub blocks: bool,
    pub call: bool,
    pub choice: u8,
}

impl Prompt {
    pub fn check(&self, mutation: u8, replay: &impl Fn(Value) -> TestCaseResult) -> TestCaseResult {
        // Keep model family × tool count coverage independent of the random seed.
        for tools in [0, 1, 2, 8] {
            let run = |api, model| check(api, self.body(api, model, tools), mutation, replay);
            for model in ["claude-sonnet-5-5", "claude-opus-4-7", UNKNOWN] {
                run("messages", model)?;
            }
            for model in ["gpt-4o", "mistral-large-4", "gemini-2.5-pro", UNKNOWN] {
                let chat = run("chat_completions", model)?;
                let responses = run("responses", model)?;
                // Mistral normalizes flat and nested functions. Other models
                // count the provider-specific JSON spelling of the tools.
                if tools == 0 || (model == "mistral-large-4" && !self.call) {
                    assert_eq!(chat, responses, "{model}, {tools} tools");
                }
            }
        }
        Ok(())
    }

    fn body(&self, api: &str, model: &str, count: usize) -> Value {
        let message = |role: &str, text: &str| {
            let kind = match (api, role) {
                ("responses", "user") => "input_text",
                ("responses", "assistant") => "output_text",
                _ => "text",
            };
            let content = if self.blocks {
                json!([{"type": kind, "text": text}])
            } else {
                json!(text)
            };
            json!({"role": role, "content": content})
        };
        let mut messages = vec![message("user", &self.first)];
        for (answer, follow_up) in &self.turns {
            messages.push(message("assistant", answer));
            messages.push(message("user", follow_up));
        }
        let mut body = json!({"model": model});
        if count > 0 {
            body["tools"] = (0..count).map(|i| self.tool(api, i)).collect();
            body["tool_choice"] = match (api, self.choice) {
                ("messages", 0) => json!({"type": "auto", "disable_parallel_tool_use": true}),
                ("messages", 1) => json!({"type": "any"}),
                ("messages", _) => json!({"type": "tool", "name": "lookup_0"}),
                (_, 0) => json!("auto"),
                (_, 1) => json!("required"),
                ("responses", _) => json!({"type": "function", "name": "lookup_0"}),
                _ => json!({"type": "function", "function": {"name": "lookup_0"}}),
            };
            if self.call {
                self.add_call(api, &mut messages);
            }
        }
        let key = if api == "responses" {
            "input"
        } else {
            "messages"
        };
        body[key] = Value::Array(messages);
        body
    }

    fn tool(&self, api: &str, index: usize) -> Value {
        let name = format!("lookup_{index}");
        let mut parameters = json!({
            "type": "object",
            "properties": {"city": {"type": "string", "description": self.suffix}}
        });
        if index > 0 {
            parameters["properties"]["distance"] = json!({
                "type": "number", "minimum": index as f64, "maximum": 1e16,
            });
        }
        match api {
            "messages" => json!({"name": name, "input_schema": parameters}),
            "responses" => json!({"type": "function", "name": name, "parameters": parameters}),
            _ => json!({"type": "function", "function": {"name": name, "parameters": parameters}}),
        }
    }

    fn add_call(&self, api: &str, messages: &mut Vec<Value>) {
        let input = json!({"city": self.first});
        let arguments = input.to_string();
        let pair = match api {
            "messages" => [
                json!({"role": "assistant", "content": [
                    {"type": "tool_use", "id": "c", "name": "lookup_0", "input": input}
                ]}),
                json!({"role": "user", "content": [
                    {"type": "tool_result", "tool_use_id": "c", "content": self.suffix}
                ]}),
            ],
            "responses" => [
                json!({"type": "function_call", "call_id": "c", "name": "lookup_0", "arguments": arguments}),
                json!({"type": "function_call_output", "call_id": "c", "output": self.suffix}),
            ],
            _ => [
                json!({"role": "assistant", "tool_calls": [{
                    "type": "function", "id": "c", "function": {"name": "lookup_0", "arguments": arguments}
                }]}),
                json!({"role": "tool", "tool_call_id": "c", "content": self.suffix}),
            ],
        };
        messages.extend(pair);
    }
}

fn request(api: &str, body: &Value) -> providers::Result<RequestEstimate> {
    let estimate = match api {
        "messages" => providers::estimate_messages,
        "chat_completions" => providers::estimate_chat_completions,
        "responses" => providers::estimate_responses,
        _ => unreachable!(),
    };
    estimate(&body.to_string())
}

fn estimate(
    api: &str,
    body: &Value,
    replay: &impl Fn(Value) -> TestCaseResult,
) -> Result<RequestEstimate, TestCaseError> {
    let result = request(api, body).unwrap_or_else(|error| panic!("{api} {body}: {error}"));
    if body["model"] == UNKNOWN {
        assert!(!result.calibrated);
    }
    let tokens = result.tokens;
    assert_eq!(
        result.total(),
        tokens.text + tokens.image + tokens.audio + tokens.overhead
    );
    replay(json!({
        "api": api, "body": body,
        "estimate": {
            "text": tokens.text, "image": tokens.image, "audio": tokens.audio,
            "overhead": tokens.overhead, "total": result.total(), "calibrated": result.calibrated
        }
    }))?;
    Ok(result)
}

fn check(
    api: &str,
    mut body: Value,
    mutation: u8,
    replay: &impl Fn(Value) -> TestCaseResult,
) -> Result<RequestEstimate, TestCaseError> {
    let result = estimate(api, &body, replay)?;
    match mutation {
        0 => body["tools"] = json!("invalid"),
        1 => body["tools"] = json!([{"type": "mcp"}]),
        _ => body["model"] = json!("invalid id"),
    }
    let error = request(api, &body).unwrap_err();
    match (mutation, error) {
        (0, providers::Error::Json(_)) => {
            replay(json!({"api": api, "body": body, "malformed": true}))?;
        }
        (1, error @ providers::Error::Unsupported { .. })
        | (2, error @ providers::Error::Runtime(_)) => {
            replay(json!({"api": api, "body": body, "error": error.to_string()}))?;
        }
        (_, error) => panic!("unexpected {api} error: {error}"),
    }
    Ok(result)
}
