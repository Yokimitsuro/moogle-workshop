//! The file with the messages: their ids, where each one starts and their texts.

use crate::error::{MessagePatchError, cancelled};
use crate::{MAX_MESSAGE_FILE_BYTES, MessageLanguage};
use std::collections::BTreeMap;

const MAX_MESSAGES: usize = 262_144;
const MAGIC: u32 = 1;

pub(crate) fn read(
    original: &[u8],
    language: MessageLanguage,
    cancel: &impl Fn() -> bool,
) -> Result<BTreeMap<u32, Vec<u8>>, MessagePatchError> {
    cancelled(cancel)?;
    if original.len() > MAX_MESSAGE_FILE_BYTES {
        return Err(MessagePatchError::FileTooLarge);
    }
    if original.len() < 8 || read_u32(original, 0)? != MAGIC {
        return Err(MessagePatchError::InvalidFile("unexpected header"));
    }
    let count = usize::try_from(read_u32(original, 4)?)
        .map_err(|_| MessagePatchError::InvalidFile("message count overflow"))?;
    if count > MAX_MESSAGES {
        return Err(MessagePatchError::InvalidFile("message count limit"));
    }
    let directory_end = count
        .checked_mul(8)
        .and_then(|size| size.checked_add(8))
        .ok_or(MessagePatchError::InvalidFile("directory length overflow"))?;
    if directory_end > original.len() {
        return Err(MessagePatchError::InvalidFile("truncated directory"));
    }

    let mut messages = BTreeMap::new();
    let mut ranges = Vec::with_capacity(count);
    let mut previous_id = None;
    for index in 0..count {
        cancelled(cancel)?;
        let record = 8 + index * 8;
        let id = read_u32(original, record)?;
        if previous_id.is_some_and(|previous| id <= previous) {
            return Err(MessagePatchError::InvalidFile(
                "message ids are not strictly ascending",
            ));
        }
        previous_id = Some(id);
        let offset = usize::try_from(read_u32(original, record + 4)?)
            .map_err(|_| MessagePatchError::InvalidFile("message offset overflow"))?;
        if offset < directory_end || offset >= original.len() {
            return Err(MessagePatchError::InvalidFile(
                "message offset out of bounds",
            ));
        }
        let end = message_end(original, offset, language)?;
        ranges.push((offset, end));
        messages.insert(id, original[offset..end].to_vec());
    }
    ranges.sort_unstable();
    for pair in ranges.windows(2) {
        // A message can be the end of another one.
        if pair[1].0 < pair[0].1 && pair[1].1 != pair[0].1 {
            return Err(MessagePatchError::InvalidFile("overlapping messages"));
        }
    }
    Ok(messages)
}

pub(crate) fn write(
    messages: &BTreeMap<u32, Vec<u8>>,
    cancel: &impl Fn() -> bool,
) -> Result<Vec<u8>, MessagePatchError> {
    let directory_size = messages
        .len()
        .checked_mul(8)
        .and_then(|size| size.checked_add(8))
        .ok_or(MessagePatchError::InvalidFile("output length overflow"))?;
    let payload_size = messages
        .values()
        .try_fold(0_usize, |total, message| total.checked_add(message.len()));
    let output_size = payload_size
        .and_then(|size| size.checked_add(directory_size))
        .ok_or(MessagePatchError::InvalidFile("output length overflow"))?;
    if output_size > MAX_MESSAGE_FILE_BYTES || messages.len() > MAX_MESSAGES {
        return Err(MessagePatchError::FileTooLarge);
    }
    let count = u32::try_from(messages.len())
        .map_err(|_| MessagePatchError::InvalidFile("message count overflow"))?;
    let mut output = Vec::with_capacity(output_size);
    output.extend(MAGIC.to_le_bytes());
    output.extend(count.to_le_bytes());
    let mut offset = directory_size;
    for (id, message) in messages {
        cancelled(cancel)?;
        output.extend(id.to_le_bytes());
        output.extend(
            u32::try_from(offset)
                .map_err(|_| MessagePatchError::InvalidFile("message offset overflow"))?
                .to_le_bytes(),
        );
        offset = offset
            .checked_add(message.len())
            .ok_or(MessagePatchError::InvalidFile("output length overflow"))?;
    }
    for message in messages.values() {
        cancelled(cancel)?;
        output.extend(message);
    }
    Ok(output)
}

/// Where a message finishes. Some bytes are commands, and the values after them can be zero.
pub(crate) fn message_end(
    bytes: &[u8],
    offset: usize,
    language: MessageLanguage,
) -> Result<usize, MessagePatchError> {
    let mut cursor = offset;
    while cursor < bytes.len() {
        let byte = bytes[cursor];
        let length = command_length(byte, language);
        cursor = cursor
            .checked_add(length)
            .ok_or(MessagePatchError::InvalidFile("message length overflow"))?;
        if cursor > bytes.len() {
            return Err(MessagePatchError::InvalidFile("truncated text command"));
        }
        if byte == 0 {
            return Ok(cursor);
        }
    }
    Err(MessagePatchError::InvalidFile("unterminated message"))
}

/// How many bytes a command has, with its values. All the texts of the PC version finish
/// where the next one starts with these numbers.
pub(crate) fn command_length(command: u8, language: MessageLanguage) -> usize {
    if language == MessageLanguage::Japanese && (0x19..=0x1f).contains(&command) {
        return 2;
    }
    match command {
        0x00..=0x03 | 0x0d | 0x10 | 0x19..=0x1f => 1,
        0x05 => 7,
        0x07 => 5,
        0x08 => 4,
        0x04 | 0x06 | 0x09..=0x0c | 0x0e | 0x16 => 2,
        0x0f => 6,
        0x11 | 0x13 => 5,
        0x12 | 0x14 | 0x15 | 0x17 | 0x18 => 3,
        _ => 1,
    }
}

pub(crate) fn read_u32(bytes: &[u8], offset: usize) -> Result<u32, MessagePatchError> {
    let value = bytes
        .get(offset..offset + 4)
        .ok_or(MessagePatchError::InvalidFile("truncated integer"))?;
    Ok(u32::from_le_bytes(value.try_into().expect("four bytes")))
}
