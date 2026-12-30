//! The choices of the pause menu.

use serde::Deserialize;

use crate::bytes::{put, read_u16, write_u16, write_u32};
use crate::error::ListPatchError;
use crate::records::{RecordEdit, patch_records};

const ENTRY_BYTES: usize = 64;

const MAX_CHOICES: usize = 4;
const PADDING_BYTES: usize = 25;

#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase", deny_unknown_fields)]
struct Choice {
    id: u16,
    message_id: u16,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase", deny_unknown_fields)]
struct SelectionEdit {
    id: u16,
    choice_num: u8,
    choice_default: u8,
    choice: Vec<Choice>,
    base_sequence: i16,
    title_sequence: i16,
    information: i32,
    entry_id: u32,
    task: i32,
    pause_mode: u8,
    flag: u8,
    sound_pause: u8,
    padding: Vec<u8>,
}

impl RecordEdit for SelectionEdit {
    type Key = u16;

    const NAME: &'static str = "selection";
    const RECORD_BYTES: usize = ENTRY_BYTES;
    const FILE_TYPE: u32 = 2;
    const KEEPS_ORDER: bool = true;
    const BAD_TABLE: fn(&'static str) -> ListPatchError = ListPatchError::InvalidSelectionTable;
    const BAD_PATCH: fn(String) -> ListPatchError = ListPatchError::InvalidSelectionPatch;

    fn key(&self) -> Self::Key {
        self.id
    }

    fn read_key(record: &[u8]) -> Self::Key {
        read_u16(record, 0)
    }

    fn write_key(key: Self::Key, record: &mut [u8]) {
        write_u16(record, 0, key);
    }

    fn check(&self) -> Result<(), String> {
        let count = usize::from(self.choice_num);
        if count > MAX_CHOICES || self.choice.len() != count {
            return Err("it must contain exactly ChoiceNum choices (maximum four)".into());
        }
        if usize::from(self.choice_default) >= count.max(1) {
            return Err("ChoiceDefault is outside its choices".into());
        }
        if self.padding.len() != PADDING_BYTES {
            return Err(format!(
                "it must contain exactly {PADDING_BYTES} padding bytes"
            ));
        }
        Ok(())
    }

    fn changes_record(&self) -> bool {
        true
    }

    fn is_complete(&self) -> bool {
        true
    }

    fn write(&self, record: &mut [u8]) -> Result<(), String> {
        record.fill(0);
        write_u16(record, 0, self.id);
        record[2] = self.choice_num;
        record[3] = self.choice_default;
        for (index, choice) in self.choice.iter().enumerate() {
            write_u16(record, 4 + index * 4, choice.id);
            write_u16(record, 6 + index * 4, choice.message_id);
        }
        put(record, 0x14, Some(self.base_sequence));
        put(record, 0x16, Some(self.title_sequence));
        put(record, 0x18, Some(self.information));
        write_u32(record, 0x1c, self.entry_id);
        put(record, 0x20, Some(self.task));
        record[0x24] = self.pause_mode;
        record[0x25] = self.flag;
        record[0x26] = self.sound_pause;
        record[0x27..].copy_from_slice(&self.padding);
        Ok(())
    }
}

/// Replaces whole records, chosen by `Id`.
pub fn patch_selection_table(
    original: &[u8],
    patch_yaml: &[u8],
    cancel: &impl Fn() -> bool,
) -> Result<Vec<u8>, ListPatchError> {
    patch_records::<SelectionEdit>(original, patch_yaml, cancel)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::records::HEADER_BYTES;

    fn fixture() -> Vec<u8> {
        let mut bytes = vec![0_u8; HEADER_BYTES + ENTRY_BYTES];
        write_u32(&mut bytes, 0, 2);
        write_u32(&mut bytes, 4, 1);
        write_u16(&mut bytes, HEADER_BYTES, 1);
        bytes[HEADER_BYTES + 2] = 1;
        bytes[HEADER_BYTES + 0x27..].fill(0xaa);
        bytes
    }

    fn record(id: u16, message: u16) -> String {
        format!(
            "- Id: {id}\n  ChoiceNum: 1\n  ChoiceDefault: 0\n  Choice:\n  - Id: 2\n    MessageId: {message}\n  BaseSequence: -1\n  TitleSequence: 13\n  Information: 14\n  EntryId: 15\n  Task: -16\n  PauseMode: 1\n  Flag: 1\n  SoundPause: 19\n  Padding: [{}]\n",
            vec!["0"; PADDING_BYTES].join(", ")
        )
    }

    #[test]
    fn replaces_existing_and_appends_new_records() {
        let patch = format!("{}{}", record(1, 100), record(7, 200));
        let output = patch_selection_table(&fixture(), patch.as_bytes(), &|| false).unwrap();
        assert_eq!(u32::from_le_bytes(output[4..8].try_into().unwrap()), 2);
        assert_eq!(output.len(), HEADER_BYTES + ENTRY_BYTES * 2);
        assert_eq!(u16::from_le_bytes(output[12..14].try_into().unwrap()), 2);
        assert_eq!(u16::from_le_bytes(output[14..16].try_into().unwrap()), 100);
        assert_eq!(
            u16::from_le_bytes(
                output[HEADER_BYTES + ENTRY_BYTES..HEADER_BYTES + ENTRY_BYTES + 2]
                    .try_into()
                    .unwrap()
            ),
            7
        );
    }

    #[test]
    fn rejects_choice_count_mismatch() {
        let patch = record(1, 100).replace("ChoiceNum: 1", "ChoiceNum: 2");
        assert!(matches!(
            patch_selection_table(&fixture(), patch.as_bytes(), &|| false),
            Err(ListPatchError::InvalidSelectionPatch(message))
                if message.contains("exactly ChoiceNum")
        ));
    }

    #[test]
    fn rejects_invalid_table_before_patching() {
        let mut original = fixture();
        original[0] = 3;
        assert_eq!(
            patch_selection_table(&original, record(1, 100).as_bytes(), &|| false),
            Err(ListPatchError::InvalidSelectionTable(
                "unexpected file type"
            ))
        );
    }

    #[test]
    fn cancellation_returns_no_output() {
        assert_eq!(
            patch_selection_table(&fixture(), record(1, 100).as_bytes(), &|| true),
            Err(ListPatchError::Cancelled)
        );
    }
}
