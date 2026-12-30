//! The map where each program starts.

use serde::Deserialize;

use crate::bytes::{read_u16, write_u16};
use crate::error::ListPatchError;
use crate::records::{RecordEdit, patch_records};

#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase", deny_unknown_fields)]
struct LocalSetEdit {
    program_id: u16,
    map_number: u16,
}

impl RecordEdit for LocalSetEdit {
    type Key = u16;

    const NAME: &'static str = "localset";
    const RECORD_BYTES: usize = 4;
    const BAD_TABLE: fn(&'static str) -> ListPatchError = ListPatchError::InvalidLocalSetTable;
    const BAD_PATCH: fn(String) -> ListPatchError = ListPatchError::InvalidLocalSetPatch;

    fn key(&self) -> Self::Key {
        self.program_id
    }

    fn read_key(record: &[u8]) -> Self::Key {
        read_u16(record, 0)
    }

    fn write_key(key: Self::Key, record: &mut [u8]) {
        write_u16(record, 0, key);
    }

    fn changes_record(&self) -> bool {
        true
    }

    fn is_complete(&self) -> bool {
        true
    }

    fn write(&self, record: &mut [u8]) -> Result<(), String> {
        write_u16(record, 2, self.map_number);
        Ok(())
    }
}

/// Changes the maps. Records are chosen by `ProgramId`.
pub fn patch_local_set_table(
    original: &[u8],
    patch_yaml: &[u8],
    cancel: &impl Fn() -> bool,
) -> Result<Vec<u8>, ListPatchError> {
    patch_records::<LocalSetEdit>(original, patch_yaml, cancel)
}
