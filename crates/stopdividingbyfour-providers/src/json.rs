//! Serde's derives accept more than the APIs do: an array of the fields in order in place of an
//! object, and a variant's index in place of its tag.

use std::{fmt, marker::PhantomData};

use serde::{
    de::{value::MapAccessDeserializer, DeserializeOwned, Error, MapAccess, Visitor},
    Deserialize, Deserializer,
};
use serde_json::{Map, Value};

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
