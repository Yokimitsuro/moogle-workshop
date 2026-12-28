//! Tables that are a list of records of the same size, each one with its own key.
//!
//! They start with the type of the file and the number of records, of 32 bits each.

use serde::de::DeserializeOwned;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Debug;

use crate::bytes::{cancelled, read_u32, write_u32};
use crate::error::ListPatchError;
use crate::limits::MAX_TABLE_BYTES;
use crate::patch::{check_edit_count, check_sizes, read_edits};

pub(crate) const HEADER_BYTES: usize = 8;

/// The changes to one record of a table, and what is special about that table.
pub(crate) trait RecordEdit: Sized {
    type Key: Copy + Debug + Ord;

    /// Name of the records in the messages.
    const NAME: &'static str;
    const RECORD_BYTES: usize;
    const FILE_TYPE: u32 = 1;
    const BAD_TABLE: fn(&'static str) -> ListPatchError;
    const BAD_PATCH: fn(String) -> ListPatchError;
    /// New records go in the order of the patch, not in the order of their keys.
    const KEEPS_ORDER: bool = false;
    /// The game's own table repeats keys. The first record is the one that changes.
    const REPEATS_KEYS: bool = false;

    fn key(&self) -> Self::Key;
    fn read_key(record: &[u8]) -> Self::Key;
    fn write_key(key: Self::Key, record: &mut [u8]);

    fn check(&self) -> Result<(), String> {
        Ok(())
    }
    fn changes_record(&self) -> bool;
    /// Whether it has everything that a new record needs.
    fn is_complete(&self) -> bool;
    fn write(&self, record: &mut [u8]) -> Result<(), String>;
}

/// Writes `declares_any`, `declares_all` and `write_fields` for optional numbers and
/// their positions in the record.
macro_rules! fields {
    ($edit:ident { $($field:ident: $offset:expr),* $(,)? }) => {
        impl $edit {
            fn declares_any(&self) -> bool {
                $(self.$field.is_some())||*
            }

            #[allow(dead_code)]
            fn declares_all(&self) -> bool {
                $(self.$field.is_some())&&*
            }

            fn write_fields(&self, record: &mut [u8]) {
                $($crate::bytes::put(record, $offset, self.$field);)*
            }
        }
    };
}
pub(crate) use fields;

/// Applies a patch that is a list of edits.
pub(crate) fn patch_records<E: RecordEdit + DeserializeOwned>(
    original: &[u8],
    patch_yaml: &[u8],
    cancel: &impl Fn() -> bool,
) -> Result<Vec<u8>, ListPatchError> {
    check_sizes(original, patch_yaml, cancel)?;
    apply_edits::<E>(
        original,
        read_edits(patch_yaml, E::NAME, E::BAD_PATCH)?,
        cancel,
    )
}

/// The same for edits that were already read.
pub(crate) fn apply_edits<E: RecordEdit>(
    original: &[u8],
    edits: Vec<E>,
    cancel: &impl Fn() -> bool,
) -> Result<Vec<u8>, ListPatchError> {
    if original.len() < HEADER_BYTES {
        return Err(E::BAD_TABLE("truncated header"));
    }
    if read_u32(original, 0) != E::FILE_TYPE {
        return Err(E::BAD_TABLE("unexpected file type"));
    }
    let (header, records) = original.split_at(HEADER_BYTES);
    let count = read_u32(original, 4) as usize;
    let mut records = edit_records(records, count, edits, cancel)?;
    let mut output = header.to_vec();
    write_u32(&mut output, 4, (records.len() / E::RECORD_BYTES) as u32);
    output.append(&mut records);
    Ok(output)
}

/// Changes the records of a table, without its header. They keep their order and every byte
/// that is not declared. New records go at the end.
pub(crate) fn edit_records<E: RecordEdit>(
    records: &[u8],
    count: usize,
    mut edits: Vec<E>,
    cancel: &impl Fn() -> bool,
) -> Result<Vec<u8>, ListPatchError> {
    if count.checked_mul(E::RECORD_BYTES) != Some(records.len()) {
        return Err(E::BAD_TABLE("entry count or trailing data"));
    }
    check_edit_count(edits.len(), E::NAME, E::BAD_PATCH)?;
    let mut positions = record_positions::<E>(records, cancel)?;
    check_edits(&edits, &positions, cancel)?;
    if !E::KEEPS_ORDER {
        edits.sort_by_key(E::key);
    }
    let mut output = records.to_vec();
    for edit in edits {
        cancelled(cancel)?;
        let key = edit.key();
        let start = *positions.entry(key).or_insert_with(|| {
            let start = output.len();
            output.resize(start + E::RECORD_BYTES, 0);
            E::write_key(key, &mut output[start..]);
            start
        });
        if HEADER_BYTES + output.len() > MAX_TABLE_BYTES {
            return Err(ListPatchError::TableTooLarge);
        }
        edit.write(&mut output[start..start + E::RECORD_BYTES])
            .map_err(E::BAD_PATCH)?;
    }
    cancelled(cancel)?;
    Ok(output)
}

fn record_positions<E: RecordEdit>(
    records: &[u8],
    cancel: &impl Fn() -> bool,
) -> Result<BTreeMap<E::Key, usize>, ListPatchError> {
    let mut positions = BTreeMap::new();
    for start in (0..records.len()).step_by(E::RECORD_BYTES) {
        cancelled(cancel)?;
        let key = E::read_key(&records[start..start + E::RECORD_BYTES]);
        if positions.contains_key(&key) {
            if E::REPEATS_KEYS {
                continue;
            }
            return Err(E::BAD_TABLE("duplicate record key"));
        }
        positions.insert(key, start);
    }
    Ok(positions)
}

fn check_edits<E: RecordEdit>(
    edits: &[E],
    positions: &BTreeMap<E::Key, usize>,
    cancel: &impl Fn() -> bool,
) -> Result<(), ListPatchError> {
    let mut keys = BTreeSet::new();
    for edit in edits {
        cancelled(cancel)?;
        let (name, key) = (E::NAME, edit.key());
        let problem = if let Err(problem) = edit.check() {
            format!("{name} {key:?}: {problem}")
        } else if !edit.changes_record() {
            format!("{name} {key:?} does not change any field")
        } else if !positions.contains_key(&key) && !edit.is_complete() {
            format!("new {name} {key:?} must declare every field")
        } else if !keys.insert(key) {
            format!("duplicate {name} {key:?}")
        } else {
            continue;
        };
        return Err(E::BAD_PATCH(problem));
    }
    Ok(())
}
