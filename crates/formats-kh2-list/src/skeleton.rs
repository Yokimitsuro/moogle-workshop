//! The bones where the characters hold their weapons.

use serde::de::Error as _;
use serde::{Deserialize, Deserializer};

use crate::bytes::{read_u32, write_u32};
use crate::error::ListPatchError;
use crate::records::{RecordEdit, fields, patch_records};

const ENTRY_BYTES: usize = 8;

#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase", deny_unknown_fields)]
struct SkeletonEdit {
    character_id: u32,
    #[serde(default, deserialize_with = "bone")]
    bone1: Option<u16>,
    #[serde(default, deserialize_with = "bone")]
    bone2: Option<u16>,
}

/// Without a bone, the number is `65535`, which is also written as `-1`.
fn bone<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Option<u16>, D::Error> {
    Option::<i32>::deserialize(deserializer)?
        .map(|bone| match bone {
            -1 => Ok(u16::MAX),
            bone => u16::try_from(bone).map_err(D::Error::custom),
        })
        .transpose()
}

fields!(SkeletonEdit { bone1: 4, bone2: 6 });

impl RecordEdit for SkeletonEdit {
    type Key = u32;

    const NAME: &'static str = "skeleton";
    const RECORD_BYTES: usize = ENTRY_BYTES;
    const KEEPS_ORDER: bool = true;
    const BAD_TABLE: fn(&'static str) -> ListPatchError = ListPatchError::InvalidSkeletonTable;
    const BAD_PATCH: fn(String) -> ListPatchError = ListPatchError::InvalidSkeletonPatch;

    fn key(&self) -> Self::Key {
        self.character_id
    }

    fn read_key(record: &[u8]) -> Self::Key {
        read_u32(record, 0)
    }

    fn write_key(key: Self::Key, record: &mut [u8]) {
        write_u32(record, 0, key);
    }

    fn changes_record(&self) -> bool {
        self.declares_any()
    }

    fn is_complete(&self) -> bool {
        self.declares_all()
    }

    fn write(&self, record: &mut [u8]) -> Result<(), String> {
        self.write_fields(record);
        Ok(())
    }
}

/// Changes the bones. Records are chosen by `CharacterId`.
pub fn patch_skeleton_table(
    original: &[u8],
    patch_yaml: &[u8],
    cancel: &impl Fn() -> bool,
) -> Result<Vec<u8>, ListPatchError> {
    patch_records::<SkeletonEdit>(original, patch_yaml, cancel)
}
