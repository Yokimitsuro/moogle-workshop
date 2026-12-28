//! Reads the words, numbers and names of a line.

use crate::error::{AreaScriptError, source_error};

/// A line up to its `#`, unless it is inside quotes.
pub(crate) fn strip_inline_comment(line: &str) -> &str {
    let mut quoted = false;
    let mut escaped = false;
    for (offset, character) in line.char_indices() {
        if escaped {
            escaped = false;
        } else if quoted && character == '\\' {
            escaped = true;
        } else if character == '"' {
            quoted = !quoted;
        } else if character == '#' && !quoted {
            return &line[..offset];
        }
    }
    line
}

/// The words of a line. Text between quotes is a single word.
pub(crate) fn tokenize(line: &str, line_number: usize) -> Result<Vec<String>, AreaScriptError> {
    let mut tokens = Vec::new();
    let mut current = String::new();
    let mut quoted = false;
    let mut escaped = false;
    for character in line.chars() {
        if escaped {
            match character {
                '"' | '\\' => current.push(character),
                _ => {
                    return Err(source_error(
                        line_number,
                        "unsupported quoted-string escape",
                    ));
                }
            }
            escaped = false;
        } else if quoted && character == '\\' {
            escaped = true;
        } else if character == '"' {
            quoted = !quoted;
        } else if character.is_whitespace() && !quoted {
            if !current.is_empty() {
                tokens.push(std::mem::take(&mut current));
            }
        } else {
            current.push(character);
        }
    }
    if quoted || escaped {
        return Err(source_error(line_number, "unterminated quoted string"));
    }
    if !current.is_empty() {
        tokens.push(current);
    }
    Ok(tokens)
}

/// Checks the number of words, with its command.
pub(crate) fn require(
    tokens: &[String],
    expected: usize,
    line: usize,
    usage: &str,
) -> Result<(), AreaScriptError> {
    if tokens.len() == expected {
        Ok(())
    } else {
        Err(source_error(line, format!("expected {usage}")))
    }
}

pub(crate) fn parse_i16(value: &str, line: usize, field: &str) -> Result<i16, AreaScriptError> {
    parse_i32(value, line, field).and_then(|value| {
        i16::try_from(value)
            .map_err(|_| source_error(line, format!("{field} must be a signed 16-bit integer")))
    })
}

pub(crate) fn parse_i32(value: &str, line: usize, field: &str) -> Result<i32, AreaScriptError> {
    let parsed = if let Some(hex) = value
        .strip_prefix("0x")
        .or_else(|| value.strip_prefix("0X"))
    {
        u32::from_str_radix(hex, 16).map(|value| value as i32)
    } else {
        value.parse::<i32>()
    };
    parsed.map_err(|_| source_error(line, format!("{field} must be a signed 32-bit integer")))
}

/// A name with zeros up to its length.
pub(crate) fn fixed_ascii(
    value: &str,
    length: usize,
    line: usize,
    field: &str,
    require_nonempty: bool,
) -> Result<Vec<u8>, AreaScriptError> {
    let bytes = value.as_bytes();
    if (require_nonempty && bytes.is_empty())
        || bytes.len() > length
        || !bytes.iter().all(u8::is_ascii)
        || bytes.contains(&0)
    {
        let qualifier = if require_nonempty {
            "one to "
        } else {
            "at most "
        };
        return Err(source_error(
            line,
            format!("{field} must contain {qualifier}{length} non-NUL ASCII bytes"),
        ));
    }
    let mut output = vec![0_u8; length];
    output[..bytes.len()].copy_from_slice(bytes);
    Ok(output)
}
