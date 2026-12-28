//! Writes the program.

use std::collections::BTreeMap;

use crate::error::{BdScriptError, check_cancel, source_error};
use crate::instructions::{ArgumentKind, instruction, instruction_words};
use crate::layout::{Layout, yaml_scalar};
use crate::limits::MAX_BINARY_BYTES;
use crate::statement::{
    DataValue, Header, LabelValue, Location, Section, Statement, StatementKind,
};
use crate::values::{parse_integer, reserve_value, scalar_value};

fn push_i32(output: &mut Vec<u8>, value: i32) {
    output.extend_from_slice(&value.to_le_bytes());
}

fn push_u16(output: &mut Vec<u8>, value: u16) {
    output.extend_from_slice(&value.to_le_bytes());
}

fn align_word(output: &mut Vec<u8>) {
    if !output.len().is_multiple_of(2) {
        output.push(0);
    }
}

fn add_zeros(output: &mut Vec<u8>, count: usize) -> Result<(), BdScriptError> {
    let length = output.len().checked_add(count);
    output.resize(length.ok_or(BdScriptError::BinaryTooLarge)?, 0);
    Ok(())
}

fn checked_range(
    value: i64,
    minimum: i64,
    maximum: i64,
    location: &Location,
    field: &str,
) -> Result<i32, BdScriptError> {
    if (minimum..=maximum).contains(&value) {
        Ok(value as i32)
    } else {
        Err(source_error(
            location,
            format!("{field} must be between {minimum} and {maximum}"),
        ))
    }
}

fn encode_instruction(
    output: &mut Vec<u8>,
    statement: &Statement,
    name: &str,
    arguments: &[String],
    labels: &BTreeMap<String, LabelValue>,
) -> Result<(), BdScriptError> {
    let descriptor = instruction(name).ok_or_else(|| {
        source_error(&statement.location, format!("unknown instruction '{name}'"))
    })?;
    let pc = i64::try_from(output.len() / 2).map_err(|_| BdScriptError::BinaryTooLarge)? - 8;
    let code_words =
        i64::try_from(instruction_words(descriptor)).map_err(|_| BdScriptError::BinaryTooLarge)?;
    let mut opcode = descriptor.opcode;
    for (kind, argument) in descriptor.arguments.iter().zip(arguments) {
        if matches!(kind, ArgumentKind::SmallSub) {
            let value = checked_range(
                scalar_value(argument, labels, &statement.location)? as i64,
                -2048,
                4095,
                &statement.location,
                "small subcode",
            )?;
            opcode |= ((value as u16) & 0x0fff) << 6;
        }
    }
    push_u16(output, opcode);
    for (kind, argument) in descriptor.arguments.iter().zip(arguments) {
        match kind {
            ArgumentKind::SmallSub => {}
            ArgumentKind::Immediate16 => {
                let value = checked_range(
                    scalar_value(argument, labels, &statement.location)? as i64,
                    i16::MIN as i64,
                    u16::MAX as i64,
                    &statement.location,
                    "16-bit immediate",
                )?;
                push_u16(output, value as u16);
            }
            ArgumentKind::Relative16 => {
                let target = scalar_value(argument, labels, &statement.location)? as i64;
                let relative = checked_range(
                    target - pc - code_words,
                    i16::MIN as i64,
                    i16::MAX as i64,
                    &statement.location,
                    "relative branch",
                )?;
                push_u16(output, relative as u16);
            }
            ArgumentKind::Immediate32 => {
                let value = if let Some(value) = parse_integer(argument) {
                    value
                } else if let Ok(float) = argument.parse::<f32>() {
                    i32::from_le_bytes(float.to_le_bytes())
                } else {
                    scalar_value(argument, labels, &statement.location)?
                };
                push_i32(output, value);
            }
            ArgumentKind::Relative32 => {
                let target = scalar_value(argument, labels, &statement.location)? as i64;
                let relative = checked_range(
                    target - pc - code_words,
                    i32::MIN as i64,
                    i32::MAX as i64,
                    &statement.location,
                    "relative branch",
                )?;
                push_i32(output, relative);
            }
            ArgumentKind::Float32 => {
                let value = if let Ok(float) = argument.parse::<f32>() {
                    float
                } else {
                    match labels.get(argument) {
                        Some(LabelValue::Constant(value)) => *value as f32,
                        _ => {
                            return Err(source_error(
                                &statement.location,
                                format!("invalid float '{argument}'"),
                            ));
                        }
                    }
                };
                if !value.is_finite() {
                    return Err(source_error(&statement.location, "float must be finite"));
                }
                output.extend_from_slice(&value.to_le_bytes());
            }
        }
    }
    Ok(())
}

fn emit_bytes(
    output: &mut Vec<u8>,
    values: &[DataValue],
    labels: &BTreeMap<String, LabelValue>,
    location: &Location,
) -> Result<(), BdScriptError> {
    for value in values {
        match value {
            DataValue::Bytes(bytes) => output.extend_from_slice(bytes),
            DataValue::Scalar(value) => {
                let value = scalar_value(value, labels, location)?.into();
                let byte = checked_range(value, i8::MIN.into(), u8::MAX.into(), location, "byte")?;
                output.push(byte as u8);
            }
        }
    }
    Ok(())
}

fn emit_words(
    output: &mut Vec<u8>,
    values: &[String],
    labels: &BTreeMap<String, LabelValue>,
    location: &Location,
) -> Result<(), BdScriptError> {
    for value in values {
        let word = if let Some(number) = parse_integer(value) {
            let (minimum, maximum) = (i16::MIN.into(), u16::MAX.into());
            checked_range(number.into(), minimum, maximum, location, "word")?
        } else {
            let value = scalar_value(value, labels, location)?.into();
            checked_range(value, -127, 255, location, "word label")?
        };
        push_u16(output, word as u16);
    }
    Ok(())
}

fn write_header(
    header: &Header,
    layout: &Layout,
    cancel: &impl Fn() -> bool,
) -> Result<Vec<u8>, BdScriptError> {
    if header.name.len() > 16 || !header.name.is_ascii() || header.name.as_bytes().contains(&0) {
        return Err(BdScriptError::InvalidHeader(
            "Name must contain at most 16 non-NUL ASCII bytes".into(),
        ));
    }
    if header.work_size < 0 || header.stack_size < 0 || header.temp_size < 0 {
        return Err(BdScriptError::InvalidHeader(
            "memory sizes cannot be negative".into(),
        ));
    }
    let mut output = Vec::with_capacity(layout.code_bytes);
    let mut name = [0_u8; 16];
    name[..header.name.len()].copy_from_slice(header.name.as_bytes());
    output.extend_from_slice(&name);
    push_i32(
        &mut output,
        header
            .work_size
            .max(i32::try_from(layout.bss_bytes).map_err(|_| BdScriptError::BinaryTooLarge)?),
    );
    push_i32(&mut output, header.stack_size);
    push_i32(&mut output, header.temp_size);
    for trigger in &header.triggers {
        check_cancel(cancel)?;
        let scalar = yaml_scalar(&trigger.address).ok_or_else(|| {
            BdScriptError::InvalidHeader("trigger Addr must be an integer or label".into())
        })?;
        let location = Location {
            source: "header".into(),
            line: 1,
        };
        let address = scalar_value(&scalar, &layout.labels, &location)?;
        if trigger.key == 0 && address == 0 {
            return Err(BdScriptError::InvalidHeader(
                "a trigger cannot equal the zero terminator".into(),
            ));
        }
        push_i32(&mut output, trigger.key);
        push_i32(&mut output, address);
    }
    output.extend_from_slice(&[0_u8; 8]);
    Ok(output)
}

pub(crate) fn emit(
    header: &Header,
    statements: &[Statement],
    layout: &Layout,
    cancel: &impl Fn() -> bool,
) -> Result<Vec<u8>, BdScriptError> {
    let Layout {
        labels, code_bytes, ..
    } = layout;
    let mut output = write_header(header, layout, cancel)?;
    let mut section = Section::Text;
    for statement in statements {
        check_cancel(cancel)?;
        match &statement.kind {
            StatementKind::Section(next) => section = *next,
            StatementKind::Equ { .. } => {}
            StatementKind::Label(_) => align_word(&mut output),
            StatementKind::Bytes(values) if section == Section::Text => {
                emit_bytes(&mut output, values, labels, &statement.location)?;
            }
            StatementKind::Words(values) if section == Section::Text => {
                align_word(&mut output);
                emit_words(&mut output, values, labels, &statement.location)?;
            }
            StatementKind::ReserveBytes(value) if section == Section::Text => {
                let count = reserve_value(value, labels, &statement.location)?;
                add_zeros(&mut output, count)?;
            }
            StatementKind::ReserveWords(value) if section == Section::Text => {
                let count = reserve_value(value, labels, &statement.location)?
                    .checked_mul(2)
                    .ok_or(BdScriptError::BinaryTooLarge)?;
                add_zeros(&mut output, count)?;
            }
            StatementKind::Instruction { name, arguments } if section == Section::Text => {
                encode_instruction(&mut output, statement, name, arguments, labels)?;
            }
            StatementKind::Bytes(_)
            | StatementKind::Words(_)
            | StatementKind::Instruction { .. } => {
                return Err(source_error(
                    &statement.location,
                    "content is not allowed in .bss",
                ));
            }
            StatementKind::ReserveBytes(_) | StatementKind::ReserveWords(_) => {}
        }
        if output.len() > MAX_BINARY_BYTES {
            return Err(BdScriptError::BinaryTooLarge);
        }
    }
    align_word(&mut output);
    if output.len() != *code_bytes {
        return Err(BdScriptError::InvalidHeader(
            "internal layout mismatch".into(),
        ));
    }
    Ok(output)
}
