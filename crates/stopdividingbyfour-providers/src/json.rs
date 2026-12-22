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
pub(crate) struct Object<T>(pub T);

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
        .serialize(&mut Serializer::with_formatter(&mut json, JsNumbers))
        .expect("a `Value` is always valid JSON");
    String::from_utf8(json).expect("JSON is UTF-8")
}

struct JsNumbers;

impl Formatter for JsNumbers {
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

/// ECMAScript's `Number::toString`: like Rust's `Display`, but with an exponent from 1e21 and
/// below 1e-6.
fn js_number(value: f64) -> String {
    if value == 0.0 {
        return "0".to_owned();
    }
    // Rust gives the same shortest digits, so only the notation differs.
    if (1e-6..1e21).contains(&value.abs()) {
        return value.to_string();
    }
    let number = format!("{value:e}");
    if value.abs() >= 1e21 {
        number.replace('e', "e+")
    } else {
        number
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
        ] {
            assert_eq!(to_string(&serde_json::from_str(json).unwrap()), expected);
        }
    }
}
