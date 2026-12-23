//! JSON as `bindings/node/requests.js` reads and writes it.
//!
//! Serde's derives accept more than the APIs do: an array of the fields in order in place of an
//! object, and a variant's index in place of its tag.

use std::{fmt, io, marker::PhantomData};

use serde::{
    de::{value::MapAccessDeserializer, DeserializeOwned, Error, MapAccess, Visitor},
    Deserialize, Deserializer, Serialize,
};
use serde_json::{ser::Formatter, Map, Serializer, Value};

/// A `T` written as an object.
#[derive(Clone, Debug)]
#[cfg_attr(feature = "schemars", derive(schemars::JsonSchema), schemars(inline))]
pub struct Object<T>(pub T);

impl<'de, T: Deserialize<'de>> Deserialize<'de> for Object<T> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct ObjectVisitor<T>(PhantomData<T>);

        impl<'de, T: Deserialize<'de>> Visitor<'de> for ObjectVisitor<T> {
            type Value = Object<T>;

            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("an object")
            }

            fn visit_map<A: MapAccess<'de>>(self, map: A) -> Result<Self::Value, A::Error> {
                T::deserialize(MapAccessDeserializer::new(map)).map(Object)
            }
        }

        deserializer.deserialize_map(ObjectVisitor(PhantomData))
    }
}

/// A `T` written as an object whose `type` is a string.
#[derive(Clone, Debug)]
#[cfg_attr(feature = "schemars", derive(schemars::JsonSchema), schemars(inline))]
pub(crate) struct Tagged<T>(pub T);

impl<'de, T: DeserializeOwned> Deserialize<'de> for Tagged<T> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        tagged(Map::deserialize(deserializer)?).map(Self)
    }
}

pub(crate) fn tagged<T: DeserializeOwned, E: Error>(object: Map<String, Value>) -> Result<T, E> {
    if !object.get("type").is_some_and(Value::is_string) {
        return Err(E::custom("`type` must be a string"));
    }
    T::deserialize(Value::Object(object)).map_err(E::custom)
}

/// Compact JSON with every number as JavaScript prints it.
pub(crate) fn to_string(value: &Value) -> String {
    let mut json = Vec::new();
    value
        .serialize(&mut Serializer::with_formatter(&mut json, JsJson::Compact))
        .expect("a `Value` is always valid JSON");
    String::from_utf8(json).expect("JSON is UTF-8")
}

/// Mistral templates render a single array of nested functions, with spaces
/// after separators. Responses supplies the function fields at the top level,
/// and legacy Chat functions omit the type tag altogether.
pub(crate) fn mistral_tools(mut tools: Vec<Value>, legacy: bool) -> String {
    for tool in &mut tools {
        if !legacy && tool["type"] != "function" {
            continue;
        }
        let function = tool.get("function").unwrap_or(tool);
        *tool = serde_json::json!({
            "type": "function",
            "function": {
                "name": function["name"],
                "description": function["description"].as_str().unwrap_or_default(),
                "parameters": function["parameters"],
            }
        });
    }
    let mut output = Vec::new();
    tools
        .serialize(&mut Serializer::with_formatter(&mut output, JsJson::Spaced))
        .expect("JSON tool definitions serialize");
    String::from_utf8(output).expect("JSON is UTF-8")
}

// Both tool templates use the same number spelling across host languages.
enum JsJson {
    Compact,
    Spaced,
}

impl Formatter for JsJson {
    fn begin_array_value<W: ?Sized + io::Write>(
        &mut self,
        writer: &mut W,
        first: bool,
    ) -> io::Result<()> {
        if !first {
            writer.write_all(match self {
                Self::Compact => b",",
                Self::Spaced => b", ",
            })?;
        }
        Ok(())
    }

    fn begin_object_key<W: ?Sized + io::Write>(
        &mut self,
        writer: &mut W,
        first: bool,
    ) -> io::Result<()> {
        self.begin_array_value(writer, first)
    }

    fn begin_object_value<W: ?Sized + io::Write>(&mut self, writer: &mut W) -> io::Result<()> {
        writer.write_all(match self {
            Self::Compact => b":",
            Self::Spaced => b": ",
        })
    }

    fn write_u64<W: ?Sized + io::Write>(&mut self, writer: &mut W, value: u64) -> io::Result<()> {
        self.write_f64(writer, value as f64)
    }

    fn write_i64<W: ?Sized + io::Write>(&mut self, writer: &mut W, value: i64) -> io::Result<()> {
        self.write_f64(writer, value as f64)
    }

    fn write_f64<W: ?Sized + io::Write>(&mut self, writer: &mut W, value: f64) -> io::Result<()> {
        writer.write_all(js_number(value).as_bytes())
    }
}

/// ECMAScript's `Number::toString`: plain decimals from 1e-6 up to 1e21, else an exponent.
fn js_number(value: f64) -> String {
    if value == 0.0 {
        return "0".to_owned();
    }
    // Of two equally close shortest spellings, `f64`'s `Display` may pick the other one than
    // JavaScript. serde_json picks the same.
    let number = Value::from(value.abs()).to_string();
    let (decimal, exponent) = number.split_once('e').unwrap_or((&number, "0"));
    let (whole, fraction) = decimal.split_once('.').unwrap_or((decimal, ""));
    let digits = format!("{whole}{fraction}");
    let significant = digits.trim_start_matches('0');
    // The value is 0.`significant` times ten to the `point`.
    let point = whole.len() as i32 - (digits.len() - significant.len()) as i32
        + exponent.parse::<i32>().expect("an exponent is an integer");
    let digits = significant.trim_end_matches('0');
    let sign = if value < 0.0 { "-" } else { "" };
    match point {
        -5..=0 => format!("{sign}0.{}{digits}", "0".repeat(-point as usize)),
        1..=21 if digits.len() <= point as usize => {
            format!("{sign}{digits:0<width$}", width = point as usize)
        }
        1..=21 => {
            let (whole, fraction) = digits.split_at(point as usize);
            format!("{sign}{whole}.{fraction}")
        }
        _ => {
            let (first, rest) = digits.split_at(1);
            let dot = if rest.is_empty() { "" } else { "." };
            format!("{sign}{first}{dot}{rest}e{:+}", point - 1)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::to_string;

    #[test]
    fn numbers_are_printed_as_in_javascript() {
        for (json, expected) in [
            ("[0, -0.0, 1.0, -7, 0.1]", "[0,0,1,-7,0.1]"),
            (
                "[1e-6, 1.5e-6, 1e-7, -1.5e-9]",
                "[0.000001,0.0000015,1e-7,-1.5e-9]",
            ),
            (
                "[1e16, 1e20, 1e21, -1.5e300]",
                "[10000000000000000,100000000000000000000,1e+21,-1.5e+300]",
            ),
            (
                "[9007199254740993, 18446744073709551615]",
                "[9007199254740992,18446744073709552000]",
            ),
            (
                "[2.9802322387695312e-8, 1513650185774539.2]",
                "[2.9802322387695312e-8,1513650185774539.2]",
            ),
        ] {
            assert_eq!(to_string(&serde_json::from_str(json).unwrap()), expected);
        }
    }
}
