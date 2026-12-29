//! Converts a text to the letters and commands of the game.

use crate::commands::encode_command;
use crate::error::MessagePatchError;
use crate::japanese_system::EncodedCharacter;
use crate::list::message_end;
use crate::{MAX_MESSAGE_FILE_BYTES, MessageLanguage, european, japanese_system};

/// `{:reset}` is a command. The rest are letters.
pub(crate) fn encode_text(
    text: &str,
    language: MessageLanguage,
) -> Result<Vec<u8>, MessagePatchError> {
    let mut output = Vec::with_capacity(text.len().saturating_add(1));
    let mut remainder = text;
    while let Some(character) = remainder.chars().next() {
        if let Some(command) = remainder.strip_prefix('{') {
            let (command, rest) = command
                .split_once('}')
                .ok_or_else(|| MessagePatchError::UnsupportedText("unterminated command".into()))?;
            remainder = rest;
            if language != MessageLanguage::Japanese
                && let Some(numeral) = european::encode_numeral(command)
            {
                output.push(numeral);
                continue;
            }
            encode_command(command, &mut output)?;
            continue;
        }
        remainder = &remainder[character.len_utf8()..];
        // A space without width, which is not seen.
        if character == '\u{200b}' {
            continue;
        }
        encode_character(character, language, &mut output)?;
        if output.len() >= MAX_MESSAGE_FILE_BYTES {
            return Err(MessagePatchError::FileTooLarge);
        }
    }
    output.push(0);
    // A command written as a number could take the letters after it as its values.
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

fn encode_character(
    character: char,
    language: MessageLanguage,
    output: &mut Vec<u8>,
) -> Result<(), MessagePatchError> {
    let encoded = if language == MessageLanguage::Japanese {
        japanese_system::encode_character(character)
    } else {
        european::encode_character(character).map(EncodedCharacter::Single)
    };
    match encoded {
        Some(EncodedCharacter::Single(byte)) => output.push(byte),
        Some(EncodedCharacter::Double(bytes)) => output.extend(bytes),
        None => {
            return Err(MessagePatchError::UnsupportedText(format!(
                "character U+{:04X}",
                character as u32
            )));
        }
    }
    Ok(())
}
