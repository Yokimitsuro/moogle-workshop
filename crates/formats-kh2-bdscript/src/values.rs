//! Numbers and texts of a script.

use std::collections::BTreeMap;

use crate::error::{BdScriptError, source_error};
use crate::statement::{DataValue, LabelValue, Location};

pub(crate) fn strip_comment(line: &str) -> &str {
    let mut quoted = false;
    for (index, character) in line.char_indices() {
        match character {
            '\'' => quoted = !quoted,
            ';' if !quoted => return &line[..index],
            _ => {}
        }
    }
    line
}

pub(crate) fn split_values(input: &str, location: &Location) -> Result<Vec<String>, BdScriptError> {
    let mut values = Vec::new();
    let mut quoted = false;
    let mut start = 0;
    for (index, character) in input.char_indices() {
        match character {
            '\'' => quoted = !quoted,
            ',' if !quoted => {
                let value = input[start..index].trim();
                if value.is_empty() {
                    return Err(source_error(location, "empty comma-separated value"));
                }
                values.push(value.to_owned());
                start = index + 1;
            }
            _ => {}
        }
    }
    if quoted {
        return Err(source_error(location, "unterminated single-quoted string"));
    }
    let value = input[start..].trim();
    if value.is_empty() {
        return Err(source_error(location, "missing value"));
    }
    values.push(value.to_owned());
    Ok(values)
}

pub(crate) fn valid_identifier(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 256
        && value.split('.').all(|part| {
            !part.is_empty()
                && part
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_')
        })
}

pub(crate) fn parse_integer(value: &str) -> Option<i32> {
    if let Some(hex) = value
        .strip_prefix("0x")
        .or_else(|| value.strip_prefix("0X"))
    {
        return u32::from_str_radix(hex, 16)
            .ok()
            .map(|number| number as i32);
    }
    value
        .parse::<i32>()
        .ok()
        .or_else(|| value.parse::<u32>().ok().map(|number| number as i32))
}

pub(crate) fn scalar_value(
    value: &str,
    labels: &BTreeMap<String, LabelValue>,
    location: &Location,
) -> Result<i32, BdScriptError> {
    if let Some(value) = parse_integer(value) {
        return Ok(value);
    }
    match labels.get(value) {
        Some(LabelValue::Constant(value) | LabelValue::Code(value) | LabelValue::Bss(value)) => {
            Ok(*value)
        }
        None => Err(source_error(location, format!("unknown label '{value}'"))),
    }
}

pub(crate) fn reserve_value(
    value: &str,
    constants: &BTreeMap<String, LabelValue>,
    location: &Location,
) -> Result<usize, BdScriptError> {
    let value = if let Some(value) = parse_integer(value) {
        value
    } else {
        match constants.get(value) {
            Some(LabelValue::Constant(value)) => *value,
            _ => {
                return Err(source_error(
                    location,
                    "reserve size must be an integer constant",
                ));
            }
        }
    };
    usize::try_from(value).map_err(|_| source_error(location, "reserve size cannot be negative"))
}

pub(crate) fn data_length(values: &[DataValue]) -> Result<usize, BdScriptError> {
    values.iter().try_fold(0_usize, |total, value| {
        total
            .checked_add(match value {
                DataValue::Scalar(_) => 1,
                DataValue::Bytes(bytes) => bytes.len(),
            })
            .ok_or(BdScriptError::BinaryTooLarge)
    })
}
