//! Read an enum from its name only.
//!
//! The derived reader also takes a unit variant written as an object (`{"pass": null}`, TOML `{ pass = {} }`), which the
//! JSON Schema and the other implementations refuse. A field that holds an enum reads it with
//! `deserialize_with = "by_name::read"` (or `read_optional`).

use std::fmt;
use std::marker::PhantomData;

use serde::Deserialize;
use serde::de::value::StrDeserializer;
use serde::de::{DeserializeOwned, Deserializer, Error, Visitor};

/// An enum that a record or a policy writes as its name.
pub(crate) trait Named: DeserializeOwned {
    /// What a refusal says was expected; it names the field.
    const EXPECTING: &'static str;
}

/// Read a required enum field.
pub(crate) fn read<'de, D: Deserializer<'de>, T: Named>(deserializer: D) -> Result<T, D::Error> {
    deserializer.deserialize_str(NameVisitor(PhantomData))
}

/// Read an optional enum field: `null` is none.
pub(crate) fn read_optional<'de, D: Deserializer<'de>, T: Named>(
    deserializer: D,
) -> Result<Option<T>, D::Error> {
    Option::<Wrapper<T>>::deserialize(deserializer).map(|v| v.map(|w| w.0))
}

struct Wrapper<T>(T);

impl<'de, T: Named> Deserialize<'de> for Wrapper<T> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        read(deserializer).map(Self)
    }
}

struct NameVisitor<T>(PhantomData<T>);

impl<T: Named> Visitor<'_> for NameVisitor<T> {
    type Value = T;

    fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(T::EXPECTING)
    }

    fn visit_str<E: Error>(self, v: &str) -> Result<T, E> {
        T::deserialize(StrDeserializer::new(v))
    }
}
