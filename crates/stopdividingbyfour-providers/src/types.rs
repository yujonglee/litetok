//! Wire types for fields the estimator reads as arbitrary JSON.
use schemars::{JsonSchema, Schema};
use serde_json::{json, Map, Value};

type OpaqueObject = Map<String, Value>;

// Only absent or null values are countable for content stored by the provider.
pub(crate) type Stored = Option<()>;
pub(crate) type Settings = Option<OpaqueObject>;
pub(crate) type Parallel = Option<bool>;
pub(crate) type Effort = Option<String>;
pub(crate) type Content = crate::request::Content<OpaqueObject>;
pub(crate) type OptionalContent = Option<Content>;
pub(crate) type Choice = Option<ToolChoice>;

#[derive(JsonSchema)]
#[schemars(untagged, inline)]
#[expect(dead_code, reason = "only used to generate declarations")]
pub(crate) enum ToolChoice {
    Name(String),
    Object(OpaqueObject),
}

// The estimator ignores the output limit and replay metadata, but callers
// can include them in request literals in either SDK.
pub(crate) fn messages(schema: &mut Schema) {
    schema.ensure_object()["properties"]["max_tokens"] = json!({"type": "integer"});
}

fn openai_options(schema: &mut Schema, output_limit: &str) {
    let fields = &mut schema.ensure_object()["properties"];
    fields[output_limit] = json!({"type": ["integer", "null"]});
    fields["metadata"] = json!({"type": ["object", "null"]});
}

pub(crate) fn chat_completions(schema: &mut Schema) {
    openai_options(schema, "max_completion_tokens");
    schema.ensure_object()["properties"]["max_tokens"] = json!({"type": ["integer", "null"]});
}

pub(crate) fn responses(schema: &mut Schema) {
    openai_options(schema, "max_output_tokens");
}

pub(crate) fn chat_message(schema: &mut Schema) {
    schema.ensure_object()["properties"]["tool_call_id"] = json!({"type": "string"});
}

fn variants(schema: &mut Schema) -> &mut [Value] {
    schema.ensure_object()["oneOf"]
        .as_array_mut()
        .expect("internally tagged enum")
}

pub(crate) fn tool_call(schema: &mut Schema) {
    for variant in variants(schema) {
        variant["properties"]["id"] = json!({"type": "string"});
    }
}

pub(crate) fn response_item(schema: &mut Schema) {
    for variant in variants(schema) {
        let fields = &mut variant["properties"];
        fields["call_id"] = json!({"type": "string"});
        for key in ["id", "status"] {
            fields[key] = json!({"type": ["string", "null"]});
        }
        if fields["type"]["const"] == "function_call" {
            fields["namespace"] = json!({"type": ["string", "null"]});
        }
        // InputItem::deserialize defaults a missing or null tag to a message.
        if fields["type"]["const"] == "message" {
            fields["type"] = json!({"enum": ["message", null]});
            variant["required"]
                .as_array_mut()
                .unwrap()
                .retain(|key| key != "type");
        }
    }
}
