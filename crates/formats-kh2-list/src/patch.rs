//! Reading the YAML of a patch.

use serde::de::{DeserializeOwned, Error, MapAccess, Visitor};
use serde::{Deserialize, Deserializer};
use std::collections::BTreeMap;
use std::collections::btree_map::Entry;
use std::fmt::{self, Debug};
use std::marker::PhantomData;

use crate::bytes::cancelled;
use crate::error::ListPatchError;
use crate::limits::{MAX_PATCH_BYTES, MAX_PATCH_ENTRIES, MAX_TABLE_BYTES};

/// The first check of every table.
pub(crate) fn check_sizes(
    original: &[u8],
    patch_yaml: &[u8],
    cancel: &impl Fn() -> bool,
) -> Result<(), ListPatchError> {
    cancelled(cancel)?;
    if original.len() > MAX_TABLE_BYTES {
        return Err(ListPatchError::TableTooLarge);
    }
    if patch_yaml.len() > MAX_PATCH_BYTES {
        return Err(ListPatchError::PatchTooLarge);
    }
    Ok(())
}

pub(crate) fn read_yaml<T: DeserializeOwned>(
    patch_yaml: &[u8],
    bad_patch: fn(String) -> ListPatchError,
) -> Result<T, ListPatchError> {
    serde_yaml_ng::from_slice(patch_yaml).map_err(|error| bad_patch(error.to_string()))
}

/// A patch must have some edits, but not too many.
pub(crate) fn check_edit_count(
    count: usize,
    table: &str,
    bad_patch: fn(String) -> ListPatchError,
) -> Result<(), ListPatchError> {
    if count == 0 {
        return Err(bad_patch(format!("at least one {table} edit is required")));
    }
    if count > MAX_PATCH_ENTRIES {
        return Err(bad_patch(format!("too many {table} edits")));
    }
    Ok(())
}

pub(crate) fn read_edits<T: DeserializeOwned>(
    patch_yaml: &[u8],
    table: &str,
    bad_patch: fn(String) -> ListPatchError,
) -> Result<Vec<T>, ListPatchError> {
    let edits: Vec<T> = read_yaml(patch_yaml, bad_patch)?;
    check_edit_count(edits.len(), table, bad_patch)?;
    Ok(edits)
}

/// A YAML map where a repeated key is an error.
#[derive(Debug)]
pub(crate) struct UniqueMap<K, V>(pub(crate) BTreeMap<K, V>);

impl<'de, K, V> Deserialize<'de> for UniqueMap<K, V>
where
    K: Deserialize<'de> + Debug + Ord,
    V: Deserialize<'de>,
{
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct Entries<K, V>(PhantomData<(K, V)>);

        impl<'de, K, V> Visitor<'de> for Entries<K, V>
        where
            K: Deserialize<'de> + Debug + Ord,
            V: Deserialize<'de>,
        {
            type Value = UniqueMap<K, V>;

            fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                formatter.write_str("a map")
            }

            fn visit_map<M: MapAccess<'de>>(self, mut map: M) -> Result<Self::Value, M::Error> {
                let mut entries = BTreeMap::new();
                while let Some((key, value)) = map.next_entry()? {
                    match entries.entry(key) {
                        Entry::Vacant(entry) => entry.insert(value),
                        Entry::Occupied(entry) => {
                            return Err(M::Error::custom(format!("duplicate {:?}", entry.key())));
                        }
                    };
                }
                Ok(UniqueMap(entries))
            }
        }

        deserializer.deserialize_map(Entries(PhantomData))
    }
}
