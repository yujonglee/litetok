//! Custom models as the language bindings take them. `bindings/node/models.js` mirrors this for the
//! WebAssembly module, and both must pass `tests/custom-models.json`.

use serde_json::{Map, Value};
use stopdividingbyfour_runtime::{CustomModel, CustomModelError, Framing, ToolFraming};

use crate::{Error, Result};

/// How the host language spells field names.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FieldCase {
    /// `per_message`
    Snake,
    /// `perMessage`
    Camel,
}

impl FieldCase {
    /// The snake case name of `field`, unless it is not spelled in this case.
    fn to_snake(self, field: &str) -> Option<String> {
        match self {
            Self::Snake => Some(field.to_string()),
            Self::Camel if field.contains('_') => None,
            Self::Camel => Some(field.chars().fold(String::new(), |mut name, char| {
                if char.is_ascii_uppercase() {
                    name.push('_');
                }
                name.push(char.to_ascii_lowercase());
                name
            })),
        }
    }
}

/// A base is resolved in the selected generation.
pub(crate) fn parse(
    json: &str,
    case: FieldCase,
    known: Option<&crate::Registry>,
) -> Result<Vec<CustomModel>> {
    let models: Value =
        serde_json::from_str(json).map_err(|error| Error::Definition(error.to_string()))?;
    let Value::Array(models) = models else {
        return Err(must_be("models", "an array"));
    };
    models
        .iter()
        .enumerate()
        .map(|(i, model)| parse_model(model, &format!("models[{i}]"), case, known))
        .collect()
}

pub(crate) fn parse_model(
    value: &Value,
    path: &str,
    case: FieldCase,
    known: Option<&crate::Registry>,
) -> Result<CustomModel> {
    let fields = object(value, path)?;
    for field in fields.keys() {
        if !matches!(field.as_str(), "id" | "base" | "framing") {
            return Err(unknown(path, field));
        }
    }
    let string = |field: &str| match fields.get(field) {
        Some(Value::String(value)) => Ok(value),
        _ => Err(must_be(&format!("{path}.{field}"), "a string")),
    };
    let id = string("id")?;
    let base = if fields.contains_key("base") {
        string("base")?
    } else {
        id
    };
    let model = match known.and_then(|registry| registry.model(base)) {
        Some(model) => CustomModel::from_base(id, model),
        None => CustomModel::new(id, base),
    };
    let mut model = model.map_err(|error| match error {
        CustomModelError::UnknownBase { .. } if !fields.contains_key("base") => Error::Definition(
            format!("{path}.base is required, because {path}.id is not one of the request models"),
        ),
        error => error.into(),
    })?;
    if let Some(framing) = fields.get("framing") {
        let path = format!("{path}.framing");
        for (field, value) in object(framing, &path)? {
            if field == "tools" {
                let path = format!("{path}.tools");
                for (field, value) in object(value, &path)? {
                    let slot = tool_field(&mut model.framing, field, case);
                    set(slot, value, &path, field)?;
                }
            } else {
                let slot = framing_field(&mut model.framing, field, case);
                set(slot, value, &path, field)?;
            }
        }
    }
    Ok(model)
}

fn framing_field<'a>(
    framing: &'a mut Framing,
    field: &str,
    case: FieldCase,
) -> Option<&'a mut usize> {
    let Framing {
        per_message,
        per_name,
        reply,
        system,
        tools: _,
    } = framing;
    Some(match case.to_snake(field)?.as_str() {
        "per_message" => per_message,
        "per_name" => per_name,
        "reply" => reply,
        "system" => system,
        _ => return None,
    })
}

fn tool_field<'a>(framing: &'a mut Framing, field: &str, case: FieldCase) -> Option<&'a mut usize> {
    let ToolFraming {
        present,
        present_serial,
        choice_any,
        choice_tool,
        single_call,
        parallel_turn,
        parallel_call,
        per_input,
    } = &mut framing.tools;
    Some(match case.to_snake(field)?.as_str() {
        "present" => present,
        "present_serial" => present_serial,
        "choice_any" => choice_any,
        "choice_tool" => choice_tool,
        "single_call" => single_call,
        "parallel_turn" => parallel_turn,
        "parallel_call" => parallel_call,
        "per_input" => per_input,
        _ => return None,
    })
}

fn set(slot: Option<&mut usize>, value: &Value, path: &str, field: &str) -> Result<()> {
    let slot = slot.ok_or_else(|| unknown(path, field))?;
    *slot = value
        .as_u64()
        .and_then(|value| usize::try_from(value).ok())
        .filter(|&value| value <= CustomModel::MAX_FRAMING)
        .ok_or_else(|| {
            let expected = format!("an integer from 0 to {}", CustomModel::MAX_FRAMING);
            must_be(&format!("{path}.{field}"), &expected)
        })?;
    Ok(())
}

fn object<'a>(value: &'a Value, path: &str) -> Result<&'a Map<String, Value>> {
    value.as_object().ok_or_else(|| must_be(path, "an object"))
}

fn must_be(path: &str, expected: &str) -> Error {
    Error::Definition(format!("{path} must be {expected}"))
}

fn unknown(path: &str, field: &str) -> Error {
    Error::Definition(format!("{path}.{field} is not a known field"))
}
