//! The names that the YAML file of the mod changes.

use serde::de::{MapAccess, Visitor};
use serde::{Deserialize, Deserializer};
use std::collections::BTreeMap;
use std::fmt;

const MAX_REPLACEMENTS: usize = 16_384;

#[derive(Debug)]
pub(crate) struct Replacements(pub(crate) BTreeMap<usize, String>);

impl<'de> Deserialize<'de> for Replacements {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        struct ReplacementsVisitor;

        impl<'de> Visitor<'de> for ReplacementsVisitor {
            type Value = Replacements;

            fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                formatter.write_str("a mapping from zero-based resource indexes to ASCII names")
            }

            fn visit_map<A>(self, mut map: A) -> Result<Self::Value, A::Error>
            where
                A: MapAccess<'de>,
            {
                let mut values = BTreeMap::new();
                while let Some((index, name)) = map.next_entry::<usize, String>()? {
                    if values.insert(index, name).is_some() {
                        return Err(serde::de::Error::custom(format!(
                            "duplicate resource index {index}"
                        )));
                    }
                    if values.len() > MAX_REPLACEMENTS {
                        return Err(serde::de::Error::custom("too many resource replacements"));
                    }
                }
                Ok(Replacements(values))
            }
        }

        deserializer.deserialize_map(ReplacementsVisitor)
    }
}
