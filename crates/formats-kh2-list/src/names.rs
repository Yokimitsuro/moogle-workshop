//! Values that a patch can write as a number or with a name.

use serde::de::Error;
use serde::{Deserialize, Deserializer};
use serde_yaml_ng::Value;

/// The number of a name is its place in the list. `|` separates two names of the same value.
pub(crate) fn number_or_name<'de, D: Deserializer<'de>>(
    deserializer: D,
    names: &[&str],
) -> Result<Option<u8>, D::Error> {
    let find = |name: &str| {
        let is_name = |known: &str| known.eq_ignore_ascii_case(name);
        let place = names.iter().position(|names| names.split('|').any(is_name));
        place.and_then(|place| u8::try_from(place).ok())
    };
    match Value::deserialize(deserializer)? {
        // In YAML, `null` can also be a value with that name.
        Value::Null => Ok(find("null")),
        Value::Number(number) => number
            .as_u64()
            .and_then(|number| u8::try_from(number).ok())
            .map(Some)
            .ok_or_else(|| D::Error::custom("expected a number from 0 to 255")),
        Value::String(name) => find(name.trim())
            .map(Some)
            .ok_or_else(|| D::Error::custom(format!("unknown value {name:?}"))),
        _ => Err(D::Error::custom("expected a number or a name")),
    }
}

/// Writes the function that reads each field.
macro_rules! named_values {
    ($($field:ident: [$($name:literal),* $(,)?]),* $(,)?) => {
        $(fn $field<'de, D: serde::Deserializer<'de>>(
            deserializer: D,
        ) -> Result<Option<u8>, D::Error> {
            $crate::names::number_or_name(deserializer, &[$($name),*])
        })*
    };
}
pub(crate) use named_values;
