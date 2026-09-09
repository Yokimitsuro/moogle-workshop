use super::{
    ListPatchError, MAX_PATCH_BYTES, MAX_PATCH_ENTRIES, MAX_TABLE_BYTES, cancelled, write_u16,
    write_u32,
};
use serde::Deserialize;
use std::collections::{BTreeMap, BTreeSet};

const HEADER_BYTES: usize = 8;
const ENTRY_BYTES: usize = 64;
const CHOICE_BYTES: usize = 4;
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

fn encode_record(edit: &SelectionEdit) -> Result<[u8; ENTRY_BYTES], ListPatchError> {
    let choice_count = usize::from(edit.choice_num);
    if choice_count > MAX_CHOICES || edit.choice.len() != choice_count {
        return Err(ListPatchError::InvalidSelectionPatch(format!(
            "selection id {} must contain exactly ChoiceNum choices (maximum four)",
            edit.id
        )));
    }
    if choice_count == 0 {
        if edit.choice_default != 0 {
            return Err(ListPatchError::InvalidSelectionPatch(format!(
                "selection id {} must use ChoiceDefault 0 when it has no choices",
                edit.id
            )));
        }
    } else if usize::from(edit.choice_default) >= choice_count {
        return Err(ListPatchError::InvalidSelectionPatch(format!(
            "selection id {} has ChoiceDefault outside its choices",
            edit.id
        )));
    }
    if edit.padding.len() != PADDING_BYTES {
        return Err(ListPatchError::InvalidSelectionPatch(format!(
            "selection id {} must contain exactly 25 padding bytes",
            edit.id
        )));
    }

    let mut record = [0_u8; ENTRY_BYTES];
    write_u16(&mut record, 0, edit.id);
    record[2] = edit.choice_num;
    record[3] = edit.choice_default;
    for (index, choice) in edit.choice.iter().enumerate() {
        let offset = 4 + index * CHOICE_BYTES;
        write_u16(&mut record, offset, choice.id);
        write_u16(&mut record, offset + 2, choice.message_id);
    }
    record[0x14..0x16].copy_from_slice(&edit.base_sequence.to_le_bytes());
    record[0x16..0x18].copy_from_slice(&edit.title_sequence.to_le_bytes());
    record[0x18..0x1c].copy_from_slice(&edit.information.to_le_bytes());
    write_u32(&mut record, 0x1c, edit.entry_id);
    record[0x20..0x24].copy_from_slice(&edit.task.to_le_bytes());
    record[0x24] = edit.pause_mode;
    record[0x25] = edit.flag;
    record[0x26] = edit.sound_pause;
    record[0x27..].copy_from_slice(&edit.padding);
    Ok(record)
}

/// Applies complete, bounded YAML records to the documented KH2 selection table.
/// Existing IDs retain their position; new IDs are appended in YAML order. The
/// original input is never modified and no output is returned after cancellation
/// or failed structural validation.
pub fn patch_selection_table(
    original: &[u8],
    patch_yaml: &[u8],
    cancel: &impl Fn() -> bool,
) -> Result<Vec<u8>, ListPatchError> {
    cancelled(cancel)?;
    if original.len() > MAX_TABLE_BYTES {
        return Err(ListPatchError::TableTooLarge);
    }
    if patch_yaml.len() > MAX_PATCH_BYTES {
        return Err(ListPatchError::PatchTooLarge);
    }
    if original.len() < HEADER_BYTES {
        return Err(ListPatchError::InvalidSelectionTable("truncated header"));
    }
    if u32::from_le_bytes(original[..4].try_into().expect("fixed header")) != 2 {
        return Err(ListPatchError::InvalidSelectionTable(
            "unexpected file type",
        ));
    }
    let count = u32::from_le_bytes(original[4..8].try_into().expect("fixed header")) as usize;
    let expected = count
        .checked_mul(ENTRY_BYTES)
        .and_then(|bytes| bytes.checked_add(HEADER_BYTES))
        .ok_or(ListPatchError::InvalidSelectionTable("length overflow"))?;
    if original.len() != expected {
        return Err(ListPatchError::InvalidSelectionTable(
            "entry count or trailing data",
        ));
    }

    let edits: Vec<SelectionEdit> = serde_yaml_ng::from_slice(patch_yaml)
        .map_err(|error| ListPatchError::InvalidSelectionPatch(error.to_string()))?;
    if edits.is_empty() {
        return Err(ListPatchError::InvalidSelectionPatch(
            "at least one selection edit is required".into(),
        ));
    }
    if edits.len() > MAX_PATCH_ENTRIES {
        return Err(ListPatchError::InvalidSelectionPatch(
            "too many selection edits".into(),
        ));
    }

    let mut offsets = BTreeMap::new();
    for index in 0..count {
        cancelled(cancel)?;
        let offset = HEADER_BYTES + index * ENTRY_BYTES;
        let id = u16::from_le_bytes(original[offset..offset + 2].try_into().expect("record"));
        if offsets.insert(id, offset).is_some() {
            return Err(ListPatchError::InvalidSelectionTable(
                "duplicate selection id",
            ));
        }
    }

    let mut patch_ids = BTreeSet::new();
    let mut encoded = Vec::with_capacity(edits.len());
    for edit in &edits {
        cancelled(cancel)?;
        if !patch_ids.insert(edit.id) {
            return Err(ListPatchError::InvalidSelectionPatch(format!(
                "duplicate selection id {}",
                edit.id
            )));
        }
        encoded.push((edit.id, encode_record(edit)?));
    }

    let added = encoded
        .iter()
        .filter(|(id, _)| !offsets.contains_key(id))
        .count();
    let output_count = count
        .checked_add(added)
        .ok_or(ListPatchError::InvalidSelectionTable("count overflow"))?;
    let output_len = output_count
        .checked_mul(ENTRY_BYTES)
        .and_then(|bytes| bytes.checked_add(HEADER_BYTES))
        .ok_or(ListPatchError::TableTooLarge)?;
    if output_len > MAX_TABLE_BYTES || output_count > u32::MAX as usize {
        return Err(ListPatchError::TableTooLarge);
    }

    let mut output = vec![0_u8; output_len];
    output[..original.len()].copy_from_slice(original);
    write_u32(&mut output, 4, output_count as u32);
    let mut next = original.len();
    for (id, record) in encoded {
        cancelled(cancel)?;
        if let Some(offset) = offsets.get(&id).copied() {
            output[offset..offset + ENTRY_BYTES].copy_from_slice(&record);
        } else {
            output[next..next + ENTRY_BYTES].copy_from_slice(&record);
            next += ENTRY_BYTES;
        }
    }
    cancelled(cancel)?;
    Ok(output)
}

#[cfg(test)]
mod tests {
    use super::*;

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
