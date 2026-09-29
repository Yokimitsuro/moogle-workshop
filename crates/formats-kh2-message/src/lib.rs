//! Independent, bounded patching for the documented KH2 message-list layout.
//! The crate accepts declarative text only and never opens game files.

use serde::de::{self, Visitor};
use serde::{Deserialize, Deserializer};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use thiserror::Error;

mod japanese_system;

/// Maximum accepted decoded message-list size.
pub const MAX_MESSAGE_FILE_BYTES: usize = 64 * 1024 * 1024;
/// Maximum accepted declarative message patch size.
pub const MAX_PATCH_BYTES: usize = 4 * 1024 * 1024;
const MAX_MESSAGES: usize = 262_144;
const MAX_PATCH_MESSAGES: usize = 65_536;
const MAGIC: u32 = 1;

/// Language column selected from a declarative message patch.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MessageLanguage {
    English,
    French,
    German,
    Italian,
    Spanish,
    Japanese,
}

/// Failure while validating or patching a documented message list.
#[derive(Debug, Error, PartialEq, Eq)]
pub enum MessagePatchError {
    #[error("message list exceeds the bounded size limit")]
    FileTooLarge,
    #[error("message patch exceeds the bounded size limit")]
    PatchTooLarge,
    #[error("invalid message list: {0}")]
    InvalidFile(&'static str),
    #[error("invalid message patch: {0}")]
    InvalidPatch(String),
    #[error("message patch selects duplicate id {0}")]
    DuplicatePatchId(u32),
    #[error("message text contains unsupported character or command: {0}")]
    UnsupportedText(String),
    #[error("message patch cancelled")]
    Cancelled,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct MessageId(u32);

impl<'de> Deserialize<'de> for MessageId {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        struct IdVisitor;
        impl Visitor<'_> for IdVisitor {
            type Value = MessageId;

            fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                formatter.write_str("a non-negative integer or a 0x-prefixed message id")
            }

            fn visit_u64<E>(self, value: u64) -> Result<Self::Value, E>
            where
                E: de::Error,
            {
                u32::try_from(value)
                    .map(MessageId)
                    .map_err(|_| E::custom("message id exceeds u32"))
            }

            fn visit_i64<E>(self, value: i64) -> Result<Self::Value, E>
            where
                E: de::Error,
            {
                u32::try_from(value)
                    .map(MessageId)
                    .map_err(|_| E::custom("message id must be a non-negative u32"))
            }

            fn visit_str<E>(self, value: &str) -> Result<Self::Value, E>
            where
                E: de::Error,
            {
                let parsed = value
                    .strip_prefix("0x")
                    .or_else(|| value.strip_prefix("0X"))
                    .map_or_else(|| value.parse::<u32>(), |hex| u32::from_str_radix(hex, 16));
                parsed
                    .map(MessageId)
                    .map_err(|_| E::custom("invalid message id"))
            }
        }
        deserializer.deserialize_any(IdVisitor)
    }
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct MessageEdit {
    id: MessageId,
    #[serde(default)]
    en: Option<String>,
    #[serde(default)]
    fr: Option<String>,
    #[serde(default)]
    gr: Option<String>,
    #[serde(default)]
    it: Option<String>,
    #[serde(default)]
    sp: Option<String>,
    #[serde(default)]
    jp: Option<String>,
}

impl MessageEdit {
    fn text(&self, language: MessageLanguage) -> Option<&str> {
        match language {
            MessageLanguage::English => self.en.as_deref(),
            MessageLanguage::French => self.fr.as_deref(),
            MessageLanguage::German => self.gr.as_deref(),
            MessageLanguage::Italian => self.it.as_deref(),
            MessageLanguage::Spanish => self.sp.as_deref(),
            MessageLanguage::Japanese => self.jp.as_deref(),
        }
    }
}

fn cancelled(cancel: &impl Fn() -> bool) -> Result<(), MessagePatchError> {
    if cancel() {
        Err(MessagePatchError::Cancelled)
    } else {
        Ok(())
    }
}

fn read_u32(bytes: &[u8], offset: usize) -> Result<u32, MessagePatchError> {
    let value = bytes
        .get(offset..offset + 4)
        .ok_or(MessagePatchError::InvalidFile("truncated integer"))?;
    Ok(u32::from_le_bytes(value.try_into().expect("four bytes")))
}

fn command_length(command: u8, language: MessageLanguage) -> usize {
    if language == MessageLanguage::Japanese && (0x19..=0x1f).contains(&command) {
        return 2;
    }
    match command {
        0x00..=0x04 | 0x06 | 0x0d | 0x10 | 0x19..=0x1f => 1,
        0x05 => 7,
        0x07 => 5,
        0x08 => 4,
        0x09..=0x0c | 0x0e | 0x16 => 2,
        0x0f => 6,
        0x11 | 0x13 => 5,
        0x12 | 0x14 | 0x15 | 0x17 | 0x18 => 3,
        _ => 1,
    }
}

fn message_end(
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

fn parse_messages(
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
        if pair[1].0 < pair[0].1 {
            return Err(MessagePatchError::InvalidFile("overlapping messages"));
        }
    }
    Ok(messages)
}

fn parse_byte(value: &str, label: &str) -> Result<u8, MessagePatchError> {
    value.trim().parse::<u8>().map_err(|_| {
        MessagePatchError::UnsupportedText(format!("{label} requires an integer from 0 to 255"))
    })
}

fn dynamic_icon_id(name: &str) -> Option<u8> {
    Some(match name.trim() {
        "dynamic-cross" => 218,
        "dynamic-circle" => 219,
        "dynamic-circle-jp" => 220,
        "dynamic-cross-jp" => 221,
        "dynamic-square" => 222,
        "dynamic-triangle" => 223,
        "dynamic-l1" => 224,
        "dynamic-r1" => 225,
        "dynamic-l2" => 226,
        "dynamic-r2" => 227,
        "dynamic-l3" => 228,
        "dynamic-r3" => 229,
        "dynamic-select" => 230,
        "dynamic-start" => 231,
        "dynamic-left-analog" => 232,
        "dynamic-right-analog" => 233,
        "dynamic-analog" => 234,
        "dynamic-dpad" => 235,
        "dynamic-dpad-up-down" => 236,
        "dynamic-dpad-left-right" => 237,
        "dynamic-dpad-up" => 238,
        "dynamic-dpad-down" => 239,
        "dynamic-dpad-left" => 240,
        "dynamic-dpad-right" => 241,
        "dynamic-left-analog-up" => 242,
        "dynamic-left-analog-down" => 243,
        "dynamic-left-analog-left" => 244,
        "dynamic-left-analog-right" => 245,
        "dynamic-right-analog-up" => 246,
        "dynamic-right-analog-down" => 247,
        "dynamic-right-analog-left" => 248,
        "dynamic-right-analog-right" => 249,
        _ => return None,
    })
}

fn encode_command(command: &str, output: &mut Vec<u8>) -> Result<(), MessagePatchError> {
    let command = command.trim();
    if command == ":reset" {
        output.push(0x03);
    } else if command == ":clear" {
        output.push(0x10);
    } else if let Some(value) = command.strip_prefix(":scale ") {
        output.extend([0x0a, parse_byte(value, "scale")?]);
    } else if let Some(value) = command.strip_prefix(":width ") {
        output.extend([0x0b, parse_byte(value, "width")?]);
    } else if let Some(value) = command.strip_prefix(":color #") {
        if value.len() != 8 || !value.bytes().all(|byte| byte.is_ascii_hexdigit()) {
            return Err(MessagePatchError::UnsupportedText(
                "color requires #RRGGBBAA".into(),
            ));
        }
        let channel = |start| u8::from_str_radix(&value[start..start + 2], 16);
        let (red, green, blue, alpha) = (channel(0), channel(2), channel(4), channel(6));
        let (red, green, blue, alpha) = match (red, green, blue, alpha) {
            (Ok(red), Ok(green), Ok(blue), Ok(alpha)) => (red, green, blue, alpha),
            _ => {
                return Err(MessagePatchError::UnsupportedText(
                    "color requires #RRGGBBAA".into(),
                ));
            }
        };
        output.extend([0x07, blue, green, red, alpha]);
    } else if let Some(value) = command.strip_prefix(":position ") {
        let Some((x, y)) = value.split_once(',') else {
            return Err(MessagePatchError::UnsupportedText(
                "position requires X,Y".into(),
            ));
        };
        let x = x
            .trim()
            .parse::<i16>()
            .map_err(|_| MessagePatchError::UnsupportedText("position X must fit i16".into()))?;
        let y = y
            .trim()
            .parse::<i16>()
            .map_err(|_| MessagePatchError::UnsupportedText("position Y must fit i16".into()))?;
        output.push(0x11);
        output.extend(x.to_le_bytes());
        output.extend(y.to_le_bytes());
    } else if let Some(value) = command.strip_prefix(":icon ") {
        let icon = dynamic_icon_id(value).ok_or_else(|| {
            MessagePatchError::UnsupportedText(format!("unknown dynamic icon {}", value.trim()))
        })?;
        output.extend([0x09, icon]);
    } else if let Some(value) = command.strip_prefix(":unk ") {
        let value = value
            .strip_prefix("0x")
            .or_else(|| value.strip_prefix("0X"))
            .unwrap_or(value);
        let byte = u8::from_str_radix(value, 16).map_err(|_| {
            MessagePatchError::UnsupportedText("unk requires one hexadecimal byte".into())
        })?;
        output.push(byte);
    } else {
        return Err(MessagePatchError::UnsupportedText(command.into()));
    }
    Ok(())
}

fn encode_character(character: char) -> Option<u8> {
    if character.is_ascii_uppercase() {
        return Some(0x2e + (character as u8 - b'A'));
    }
    if character.is_ascii_lowercase() {
        return Some(0x9a + (character as u8 - b'a'));
    }
    if character.is_ascii_digit() {
        return Some(0x90 + (character as u8 - b'0'));
    }
    Some(match character {
        ' ' => 0x01,
        '\n' => 0x02,
        '+' => 0x2b,
        '−' => 0x2c,
        'ₓ' => 0x2d,
        '!' => 0x48,
        '?' => 0x49,
        '%' => 0x4a,
        '/' => 0x4b,
        '※' => 0x4c,
        '、' => 0x4d,
        '。' => 0x4e,
        '.' => 0x4f,
        ',' => 0x50,
        ';' => 0x51,
        ':' => 0x52,
        '…' => 0x53,
        '-' => 0x54,
        '–' => 0x55,
        '〜' => 0x56,
        '(' => 0x5a,
        ')' => 0x5b,
        '「' => 0x5c,
        '」' => 0x5d,
        '『' => 0x5e,
        '』' => 0x5f,
        '“' => 0x60,
        '”' => 0x61,
        '[' => 0x62,
        ']' => 0x63,
        '<' => 0x64,
        '>' => 0x65,
        '⤷' => 0x68,
        '♩' => 0x69,
        '⇾' => 0x6a,
        '⇽' => 0x6b,
        '◯' => 0x6c,
        '✕' => 0x6d,
        'α' => 0x7f,
        'β' => 0x80,
        'γ' => 0x81,
        '⭑' => 0x82,
        '⭒' => 0x83,
        '&' => 0x86,
        '#' => 0x87,
        '®' => 0x88,
        '▴' => 0x89,
        '▾' => 0x8a,
        '▸' => 0x8b,
        '◂' => 0x8c,
        '°' => 0x8d,
        'Æ' => 0xb4,
        'æ' => 0xb5,
        'ß' => 0xb6,
        'à' => 0xb7,
        'á' => 0xb8,
        'â' => 0xb9,
        'ä' => 0xba,
        'è' => 0xbb,
        'é' => 0xbc,
        'ê' => 0xbd,
        'ë' => 0xbe,
        'ì' => 0xbf,
        'í' => 0xc0,
        'î' => 0xc1,
        'ï' => 0xc2,
        'ñ' => 0xc3,
        'ò' => 0xc4,
        'ó' => 0xc5,
        'ô' => 0xc6,
        'ö' => 0xc7,
        'ù' => 0xc8,
        'ú' => 0xc9,
        'û' => 0xca,
        'ü' => 0xcb,
        'º' => 0xcc,
        '—' => 0xcd,
        '»' => 0xce,
        '«' => 0xcf,
        'À' => 0xd0,
        'Á' => 0xd1,
        'Â' => 0xd2,
        'Ä' => 0xd3,
        'È' => 0xd4,
        'É' => 0xd5,
        'Ê' => 0xd6,
        'Ë' => 0xd7,
        'Ì' => 0xd8,
        'Í' => 0xd9,
        'Î' => 0xda,
        'Ï' => 0xdb,
        'Ñ' => 0xdc,
        'Ò' => 0xdd,
        'Ó' => 0xde,
        'Ô' => 0xdf,
        'Ö' => 0xe0,
        'Ù' => 0xe1,
        'Ú' => 0xe2,
        'Û' => 0xe3,
        'Ü' => 0xe4,
        '¡' => 0xe5,
        '¿' => 0xe6,
        'Ç' => 0xe7,
        'ç' => 0xe8,
        '‛' => 0xe9,
        '’' => 0xea,
        '`' => 0xeb,
        '´' => 0xec,
        '"' => 0xed,
        '\'' => 0xee,
        '★' => 0xef,
        '☆' => 0xf0,
        '■' => 0xf1,
        '□' => 0xf2,
        '▲' => 0xf3,
        '△' => 0xf4,
        '●' => 0xf5,
        '○' => 0xf6,
        '♪' => 0xf7,
        '♫' => 0xf8,
        '→' => 0xf9,
        '←' => 0xfa,
        '↑' => 0xfb,
        '↓' => 0xfc,
        '・' => 0xfd,
        '❤' => 0xfe,
        _ => return None,
    })
}

fn encode_text(text: &str, language: MessageLanguage) -> Result<Vec<u8>, MessagePatchError> {
    let mut output = Vec::with_capacity(text.len().saturating_add(1));
    let mut remainder = text;
    while !remainder.is_empty() {
        if let Some(command) = remainder.strip_prefix('{') {
            let end = command
                .find('}')
                .ok_or_else(|| MessagePatchError::UnsupportedText("unterminated command".into()))?;
            encode_command(&command[..end], &mut output)?;
            remainder = &command[end + 1..];
            continue;
        }
        let character = remainder.chars().next().expect("non-empty text");
        if language == MessageLanguage::Japanese {
            match japanese_system::encode_character(character).ok_or_else(|| {
                MessagePatchError::UnsupportedText(format!("character U+{:04X}", character as u32))
            })? {
                japanese_system::EncodedCharacter::Single(byte) => output.push(byte),
                japanese_system::EncodedCharacter::Double(bytes) => output.extend(bytes),
            }
        } else {
            let byte = encode_character(character).ok_or_else(|| {
                MessagePatchError::UnsupportedText(format!("character U+{:04X}", character as u32))
            })?;
            output.push(byte);
        }
        remainder = &remainder[character.len_utf8()..];
        if output.len() >= MAX_MESSAGE_FILE_BYTES {
            return Err(MessagePatchError::FileTooLarge);
        }
    }
    output.push(0);
    let end = message_end(&output, 0, language).map_err(|_| {
        MessagePatchError::UnsupportedText("raw command sequence is truncated".into())
    })?;
    if end != output.len() {
        return Err(MessagePatchError::UnsupportedText(
            "raw command sequence terminates the message before its text ends".into(),
        ));
    }
    Ok(output)
}

fn build_messages(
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

/// Applies one language column from a bounded YAML patch to a validated message list.
///
/// Existing messages are preserved byte-for-byte. Patch IDs may replace or add
/// messages. The rebuilt directory is canonical and sorted by numeric ID.
pub fn patch_system_messages(
    original: &[u8],
    patch_yaml: &[u8],
    language: MessageLanguage,
    cancel: &impl Fn() -> bool,
) -> Result<Vec<u8>, MessagePatchError> {
    cancelled(cancel)?;
    if patch_yaml.len() > MAX_PATCH_BYTES {
        return Err(MessagePatchError::PatchTooLarge);
    }
    let mut messages = parse_messages(original, language, cancel)?;
    let patch_yaml = patch_yaml
        .strip_prefix(&[0xef, 0xbb, 0xbf])
        .unwrap_or(patch_yaml);
    let edits: Vec<MessageEdit> = serde_yaml_ng::from_slice(patch_yaml)
        .map_err(|error| MessagePatchError::InvalidPatch(error.to_string()))?;
    if edits.is_empty() || edits.len() > MAX_PATCH_MESSAGES {
        return Err(MessagePatchError::InvalidPatch(
            "message patch must contain a bounded non-empty sequence".into(),
        ));
    }
    let mut selected = 0_usize;
    let mut ids = BTreeSet::new();
    for edit in edits {
        cancelled(cancel)?;
        if !ids.insert(edit.id.0) {
            return Err(MessagePatchError::DuplicatePatchId(edit.id.0));
        }
        if let Some(text) = edit.text(language) {
            messages.insert(edit.id.0, encode_text(text, language)?);
            selected += 1;
        }
    }
    if selected == 0 {
        return Err(MessagePatchError::InvalidPatch(
            "no message contains the selected language".into(),
        ));
    }
    build_messages(&messages, cancel)
}

#[cfg(test)]
mod tests;
