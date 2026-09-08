use super::{
    ListPatchError, MAX_PATCH_BYTES, MAX_PATCH_ENTRIES, MAX_TABLE_BYTES, cancelled, write_u16,
    write_u32,
};
use serde::Deserialize;
use std::collections::BTreeSet;

const HEADER_BYTES: usize = 8;
const DIRECTORY_BYTES: usize = 8;
const CONTENT_BYTES: usize = 8;
const TERMINATOR_BYTES: usize = 4;

#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase", deny_unknown_fields)]
struct ContentPatch {
    code_type: u16,
    unknown: u16,
    text_id: u16,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase", deny_unknown_fields)]
struct LibrettoPatch {
    talk_message_id: u16,
    #[serde(rename = "Type")]
    message_type: u16,
    contents: Vec<ContentPatch>,
}

#[derive(Debug)]
struct Record {
    id: u16,
    message_type: u16,
    contents: Vec<u8>,
}

fn supported_code(code: u16) -> bool {
    code == 1 || (0x100..=0x113).contains(&code)
}

fn parse_original(
    original: &[u8],
    cancel: &impl Fn() -> bool,
) -> Result<Vec<Record>, ListPatchError> {
    if original.len() < HEADER_BYTES {
        return Err(ListPatchError::InvalidLibrettoTable("truncated header"));
    }
    if u32::from_le_bytes(original[..4].try_into().expect("fixed header")) != 3 {
        return Err(ListPatchError::InvalidLibrettoTable(
            "unexpected table version",
        ));
    }
    let count = u32::from_le_bytes(original[4..8].try_into().expect("fixed header")) as usize;
    let directory_end = count
        .checked_mul(DIRECTORY_BYTES)
        .and_then(|bytes| bytes.checked_add(HEADER_BYTES))
        .ok_or(ListPatchError::InvalidLibrettoTable("length overflow"))?;
    if directory_end > original.len() {
        return Err(ListPatchError::InvalidLibrettoTable("truncated directory"));
    }
    if count == 0 {
        return if original.len() == HEADER_BYTES {
            Ok(Vec::new())
        } else {
            Err(ListPatchError::InvalidLibrettoTable("trailing data"))
        };
    }

    let mut ids = BTreeSet::new();
    let mut directory = Vec::with_capacity(count);
    for index in 0..count {
        cancelled(cancel)?;
        let offset = HEADER_BYTES + index * DIRECTORY_BYTES;
        let id = u16::from_le_bytes(original[offset..offset + 2].try_into().expect("fixed id"));
        let message_type = u16::from_le_bytes(
            original[offset + 2..offset + 4]
                .try_into()
                .expect("fixed type"),
        );
        let content_offset = u32::from_le_bytes(
            original[offset + 4..offset + 8]
                .try_into()
                .expect("fixed offset"),
        ) as usize;
        if !ids.insert(id) {
            return Err(ListPatchError::InvalidLibrettoTable("duplicate message id"));
        }
        if message_type > 3 {
            return Err(ListPatchError::InvalidLibrettoTable("unknown message type"));
        }
        directory.push((id, message_type, content_offset));
    }
    if directory[0].2 != directory_end {
        return Err(ListPatchError::InvalidLibrettoTable("first content offset"));
    }

    let mut records = Vec::with_capacity(count);
    for (index, &(id, message_type, start)) in directory.iter().enumerate() {
        cancelled(cancel)?;
        let end = directory
            .get(index + 1)
            .map_or(original.len(), |record| record.2);
        if start > end || end > original.len() || end - start < TERMINATOR_BYTES {
            return Err(ListPatchError::InvalidLibrettoTable("content offset range"));
        }
        let block = &original[start..end];
        if !(block.len() - TERMINATOR_BYTES).is_multiple_of(CONTENT_BYTES)
            || block[block.len() - TERMINATOR_BYTES..] != [0; TERMINATOR_BYTES]
        {
            return Err(ListPatchError::InvalidLibrettoTable(
                "content records or terminator",
            ));
        }
        for content in block[..block.len() - TERMINATOR_BYTES]
            .as_chunks::<CONTENT_BYTES>()
            .0
        {
            if u16::from_le_bytes(content[..2].try_into().expect("fixed code")) == 0 {
                return Err(ListPatchError::InvalidLibrettoTable("zero content code"));
            }
        }
        records.push(Record {
            id,
            message_type,
            contents: block.to_vec(),
        });
    }
    Ok(records)
}

fn encode_contents(edit: &LibrettoPatch) -> Vec<u8> {
    let mut output = Vec::with_capacity(edit.contents.len() * CONTENT_BYTES + TERMINATOR_BYTES);
    for content in &edit.contents {
        output.extend_from_slice(&content.code_type.to_le_bytes());
        output.extend_from_slice(&content.unknown.to_le_bytes());
        output.extend_from_slice(&content.text_id.to_le_bytes());
        output.extend_from_slice(&0_u16.to_le_bytes());
    }
    output.extend_from_slice(&0_u32.to_le_bytes());
    output
}

/// Applies a bounded declarative patch to a validated KH2 libretto table.
///
/// Existing message entries retain their order. New IDs append in source order.
/// Undeclared records and their reserved content bytes are preserved exactly.
pub fn patch_libretto_table(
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
    let mut records = parse_original(original, cancel)?;
    let edits: Vec<LibrettoPatch> = serde_yaml_ng::from_slice(patch_yaml)
        .map_err(|error| ListPatchError::InvalidLibrettoPatch(error.to_string()))?;
    if edits.is_empty() {
        return Err(ListPatchError::InvalidLibrettoPatch(
            "at least one libretto edit is required".into(),
        ));
    }
    if edits.len() > MAX_PATCH_ENTRIES {
        return Err(ListPatchError::InvalidLibrettoPatch(
            "too many libretto edits".into(),
        ));
    }
    let mut edit_ids = BTreeSet::new();
    for edit in &edits {
        if !edit_ids.insert(edit.talk_message_id) {
            return Err(ListPatchError::InvalidLibrettoPatch(format!(
                "duplicate message id {}",
                edit.talk_message_id
            )));
        }
        if edit.message_type > 3 {
            return Err(ListPatchError::InvalidLibrettoPatch(format!(
                "message id {} has an unsupported Type",
                edit.talk_message_id
            )));
        }
        if edit.contents.len() > MAX_PATCH_ENTRIES {
            return Err(ListPatchError::InvalidLibrettoPatch(format!(
                "message id {} has too many contents",
                edit.talk_message_id
            )));
        }
        if let Some(content) = edit
            .contents
            .iter()
            .find(|content| !supported_code(content.code_type))
        {
            return Err(ListPatchError::InvalidLibrettoPatch(format!(
                "message id {} has unsupported CodeType {}",
                edit.talk_message_id, content.code_type
            )));
        }
    }

    for edit in &edits {
        cancelled(cancel)?;
        let contents = encode_contents(edit);
        if let Some(record) = records
            .iter_mut()
            .find(|record| record.id == edit.talk_message_id)
        {
            record.message_type = edit.message_type;
            record.contents = contents;
        } else {
            records.push(Record {
                id: edit.talk_message_id,
                message_type: edit.message_type,
                contents,
            });
        }
    }

    let directory_len = records
        .len()
        .checked_mul(DIRECTORY_BYTES)
        .and_then(|bytes| bytes.checked_add(HEADER_BYTES))
        .ok_or(ListPatchError::TableTooLarge)?;
    let output_len = records.iter().try_fold(directory_len, |length, record| {
        length
            .checked_add(record.contents.len())
            .ok_or(ListPatchError::TableTooLarge)
    })?;
    if output_len > MAX_TABLE_BYTES || records.len() > u32::MAX as usize {
        return Err(ListPatchError::TableTooLarge);
    }

    let mut output = vec![0; directory_len];
    write_u32(&mut output, 0, 3);
    write_u32(&mut output, 4, records.len() as u32);
    let mut content_offset = directory_len;
    for (index, record) in records.iter().enumerate() {
        cancelled(cancel)?;
        if content_offset > u32::MAX as usize {
            return Err(ListPatchError::TableTooLarge);
        }
        let directory = HEADER_BYTES + index * DIRECTORY_BYTES;
        write_u16(&mut output, directory, record.id);
        write_u16(&mut output, directory + 2, record.message_type);
        write_u32(&mut output, directory + 4, content_offset as u32);
        output.extend_from_slice(&record.contents);
        content_offset += record.contents.len();
    }
    cancelled(cancel)?;
    Ok(output)
}
