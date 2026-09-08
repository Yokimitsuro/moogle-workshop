//! Independent, bounded compiler and patcher for declarative KH2 area scripts.

use std::collections::{BTreeMap, BTreeSet};
use thiserror::Error;

/// Maximum accepted size of one declarative source.
pub const MAX_AREA_SCRIPT_SOURCE_BYTES: usize = 2 * 1024 * 1024;
/// Maximum accepted or generated area-script binary size.
pub const MAX_AREA_SCRIPT_BYTES: usize = 8 * 1024 * 1024;

const TERMINATOR: [u8; 4] = [0xff, 0xff, 0, 0];

/// Failure while parsing, compiling, or patching an area script.
#[derive(Debug, Error, PartialEq, Eq)]
pub enum AreaScriptError {
    #[error("area-script source exceeds the bounded size limit")]
    SourceTooLarge,
    #[error("area-script binary exceeds the bounded size limit")]
    BinaryTooLarge,
    #[error("invalid area-script source at line {line}: {message}")]
    InvalidSource { line: usize, message: String },
    #[error("invalid area-script binary: {0}")]
    InvalidBinary(&'static str),
    #[error("area-script operation cancelled")]
    Cancelled,
}

#[derive(Debug, Clone)]
struct Program {
    id: u16,
    body: Vec<u8>,
}

#[derive(Debug, Default)]
struct ProgramBuilder {
    id: u16,
    body: Vec<u8>,
    area: Option<Vec<u8>>,
}

fn cancelled(cancel: &impl Fn() -> bool) -> Result<(), AreaScriptError> {
    if cancel() {
        Err(AreaScriptError::Cancelled)
    } else {
        Ok(())
    }
}

fn source_error(line: usize, message: impl Into<String>) -> AreaScriptError {
    AreaScriptError::InvalidSource {
        line,
        message: message.into(),
    }
}

fn push_u16(output: &mut Vec<u8>, value: u16) {
    output.extend_from_slice(&value.to_le_bytes());
}

fn push_i16(output: &mut Vec<u8>, value: i16) {
    output.extend_from_slice(&value.to_le_bytes());
}

fn push_u32(output: &mut Vec<u8>, value: u32) {
    output.extend_from_slice(&value.to_le_bytes());
}

fn parse_u16(value: &str, line: usize, field: &str) -> Result<u16, AreaScriptError> {
    parse_u32(value, line, field).and_then(|value| {
        u16::try_from(value)
            .map_err(|_| source_error(line, format!("{field} must be a 16-bit integer")))
    })
}

fn parse_u32(value: &str, line: usize, field: &str) -> Result<u32, AreaScriptError> {
    let parsed = if let Some(hex) = value
        .strip_prefix("0x")
        .or_else(|| value.strip_prefix("0X"))
    {
        u32::from_str_radix(hex, 16)
    } else {
        value.parse::<u32>()
    };
    parsed.map_err(|_| source_error(line, format!("{field} must be a 32-bit integer")))
}

fn parse_i16(value: &str, line: usize, field: &str) -> Result<i16, AreaScriptError> {
    value
        .parse::<i16>()
        .map_err(|_| source_error(line, format!("{field} must be a signed 16-bit integer")))
}

fn tokenize(line: &str, line_number: usize) -> Result<Vec<String>, AreaScriptError> {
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

fn require<'a>(
    tokens: &'a [String],
    expected: usize,
    line: usize,
    usage: &str,
) -> Result<&'a [String], AreaScriptError> {
    if tokens.len() == expected {
        Ok(tokens)
    } else {
        Err(source_error(line, format!("expected {usage}")))
    }
}

fn emit_command(
    output: &mut Vec<u8>,
    opcode: u16,
    payload: &[u8],
    line: usize,
) -> Result<(), AreaScriptError> {
    if !payload.len().is_multiple_of(4) {
        return Err(source_error(line, "internal command alignment error"));
    }
    let words = u16::try_from(payload.len() / 4)
        .map_err(|_| source_error(line, "command payload is too large"))?;
    push_u16(output, opcode);
    push_u16(output, words);
    output.extend_from_slice(payload);
    Ok(())
}

fn flush_area(program: &mut ProgramBuilder, line: usize) -> Result<(), AreaScriptError> {
    if let Some(payload) = program.area.take() {
        emit_command(&mut program.body, 0x0c, &payload, line)?;
    }
    Ok(())
}

fn finish_program(
    current: &mut Option<ProgramBuilder>,
    programs: &mut Vec<Program>,
    seen: &mut BTreeSet<u16>,
    line: usize,
) -> Result<(), AreaScriptError> {
    let Some(mut program) = current.take() else {
        return Ok(());
    };
    flush_area(&mut program, line)?;
    if !seen.insert(program.id) {
        return Err(source_error(
            line,
            format!("program {:#x} is declared more than once", program.id),
        ));
    }
    let length = program
        .body
        .len()
        .checked_add(4)
        .ok_or_else(|| source_error(line, "program is too large"))?;
    u16::try_from(length).map_err(|_| source_error(line, "program exceeds 65535 bytes"))?;
    programs.push(Program {
        id: program.id,
        body: program.body,
    });
    Ok(())
}

fn compile_nested(
    area: &mut Vec<u8>,
    tokens: &[String],
    line: usize,
) -> Result<(), AreaScriptError> {
    match tokens.first().map(String::as_str) {
        Some("SetProgressFlag") => {
            require(tokens, 2, line, "SetProgressFlag <flag>")?;
            push_u16(area, 0x02);
            push_u16(area, parse_u16(&tokens[1], line, "progress flag")?);
        }
        Some("SetEvent") => {
            require(tokens, 4, line, "SetEvent \"<event>\" Type <type>")?;
            if tokens[2] != "Type" {
                return Err(source_error(line, "SetEvent requires the Type keyword"));
            }
            let event = tokens[1].as_bytes();
            if event.is_empty() || event.len() > 4 || !event.iter().all(u8::is_ascii_graphic) {
                return Err(source_error(
                    line,
                    "event must contain one to four printable ASCII bytes",
                ));
            }
            push_u16(area, 0);
            push_u16(area, parse_u16(&tokens[3], line, "event type")?);
            area.extend_from_slice(event);
            area.resize(area.len() + (4 - event.len()), 0);
        }
        Some("SetPartyMenu") => {
            require(tokens, 2, line, "SetPartyMenu <value>")?;
            push_u16(area, 0x07);
            push_u16(area, parse_u16(&tokens[1], line, "party-menu value")?);
        }
        Some("SetUnk05") => {
            require(tokens, 2, line, "SetUnk05 <value>")?;
            push_u16(area, 0x05);
            push_u16(area, parse_u16(&tokens[1], line, "SetUnk05 value")?);
        }
        Some("SetInventory") => {
            require(tokens, 2, line, "SetInventory <item>")?;
            let mut payload = Vec::with_capacity(4);
            push_u32(&mut payload, parse_u32(&tokens[1], line, "inventory item")?);
            emit_command(area, 0x06, &payload, line)?;
        }
        Some("SetJump") => {
            require(
                tokens,
                13,
                line,
                "SetJump Type <n> World <id> Area <n> Entrance <n> LocalSet <n> FadeType <n>",
            )?;
            for (index, keyword) in [
                (1, "Type"),
                (3, "World"),
                (5, "Area"),
                (7, "Entrance"),
                (9, "LocalSet"),
                (11, "FadeType"),
            ] {
                if tokens[index] != keyword {
                    return Err(source_error(line, format!("SetJump requires {keyword}")));
                }
            }
            let worlds = [
                "ZZ", "ES", "TT", "DI", "HB", "BB", "HE", "AL", "MU", "PO", "LK", "LM", "DC", "WI",
                "NM", "WM", "CA", "TR", "EH",
            ];
            let world = worlds
                .iter()
                .position(|candidate| *candidate == tokens[4])
                .and_then(|value| u16::try_from(value).ok())
                .ok_or_else(|| source_error(line, "unknown world identifier"))?;
            push_u16(area, 0x01);
            push_u16(area, 0);
            push_u16(area, parse_u16(&tokens[2], line, "jump type")?);
            push_u16(area, world);
            push_u16(area, parse_u16(&tokens[6], line, "area")?);
            push_u16(area, parse_u16(&tokens[8], line, "entrance")?);
            push_u16(area, parse_u16(&tokens[10], line, "local set")?);
            push_u16(area, parse_u16(&tokens[12], line, "fade type")?);
        }
        Some(command) => {
            return Err(source_error(
                line,
                format!("unsupported AreaSettings command '{command}'"),
            ));
        }
        None => {}
    }
    Ok(())
}

fn compile_top_level(
    program: &mut ProgramBuilder,
    tokens: &[String],
    line: usize,
) -> Result<(), AreaScriptError> {
    flush_area(program, line)?;
    match tokens.first().map(String::as_str) {
        Some("Party") => {
            require(tokens, 2, line, "Party DEFAULT|NO_FRIEND")?;
            let value = match tokens[1].as_str() {
                "DEFAULT" => 1,
                "NO_FRIEND" => 0,
                _ => {
                    return Err(source_error(
                        line,
                        "only Party DEFAULT and Party NO_FRIEND are verified",
                    ));
                }
            };
            emit_command(&mut program.body, 0x0f, &[value, 0, 0, 0], line)?;
        }
        Some("Bgm") => {
            require(tokens, 3, line, "Bgm <primary|Default> <secondary|Default>")?;
            let primary = if tokens[1] == "Default" {
                0
            } else {
                parse_u16(&tokens[1], line, "primary BGM")?
            };
            let secondary = if tokens[2] == "Default" {
                0
            } else {
                parse_u16(&tokens[2], line, "secondary BGM")?
            };
            let mut payload = Vec::with_capacity(4);
            push_u16(&mut payload, primary);
            push_u16(&mut payload, secondary);
            emit_command(&mut program.body, 0x10, &payload, line)?;
        }
        Some("Layout") => {
            require(tokens, 2, line, "Layout \"<path>\"")?;
            let value = tokens[1].as_bytes();
            if value.len() > 32 || !value.iter().all(u8::is_ascii) || value.contains(&0) {
                return Err(source_error(
                    line,
                    "layout must contain at most 32 non-NUL ASCII bytes",
                ));
            }
            let mut payload = [0_u8; 32];
            payload[..value.len()].copy_from_slice(value);
            emit_command(&mut program.body, 0x16, &payload, line)?;
        }
        Some("MapScript") => {
            require(tokens, 2, line, "MapScript <id>")?;
            let mut payload = Vec::with_capacity(4);
            push_u32(
                &mut payload,
                u32::from(parse_u16(&tokens[1], line, "map script")?),
            );
            emit_command(&mut program.body, 0x0a, &payload, line)?;
        }
        Some("Capacity") => {
            require(tokens, 2, line, "Capacity <value>")?;
            let mut payload = Vec::with_capacity(4);
            push_u32(&mut payload, parse_u32(&tokens[1], line, "capacity")?);
            emit_command(&mut program.body, 0x04, &payload, line)?;
        }
        Some("Spawn") => {
            require(tokens, 2, line, "Spawn \"<name>\"")?;
            let value = tokens[1].as_bytes();
            if value.is_empty() || value.len() > 4 || !value.iter().all(u8::is_ascii_graphic) {
                return Err(source_error(
                    line,
                    "spawn name must contain one to four printable ASCII bytes",
                ));
            }
            let mut payload = [0_u8; 4];
            payload[..value.len()].copy_from_slice(value);
            emit_command(&mut program.body, 0, &payload, line)?;
        }
        Some("StatusFlag3") => {
            require(tokens, 1, line, "StatusFlag3")?;
            emit_command(&mut program.body, 0x14, &[], line)?;
        }
        Some("Mission") => {
            require(tokens, 3, line, "Mission <id> \"<name>\"")?;
            let name = tokens[2].as_bytes();
            if name.len() > 32 || !name.iter().all(u8::is_ascii) || name.contains(&0) {
                return Err(source_error(
                    line,
                    "mission name must contain at most 32 non-NUL ASCII bytes",
                ));
            }
            let mut payload = Vec::with_capacity(36);
            push_u32(&mut payload, parse_u32(&tokens[1], line, "mission id")?);
            payload.extend_from_slice(name);
            payload.resize(36, 0);
            emit_command(&mut program.body, 0x15, &payload, line)?;
        }
        Some("BattleLevel") => {
            require(tokens, 2, line, "BattleLevel <value>")?;
            let mut payload = Vec::with_capacity(4);
            push_u32(&mut payload, parse_u32(&tokens[1], line, "battle level")?);
            emit_command(&mut program.body, 0x1e, &payload, line)?;
        }
        Some("Unk1d") => {
            require(tokens, 2, line, "Unk1d <value>")?;
            let mut payload = Vec::with_capacity(4);
            push_u32(&mut payload, parse_u32(&tokens[1], line, "Unk1d value")?);
            emit_command(&mut program.body, 0x1d, &payload, line)?;
        }
        Some("AreaSettings") => {
            require(tokens, 3, line, "AreaSettings <id> <local-set>")?;
            let mut payload = Vec::new();
            push_u16(
                &mut payload,
                parse_u16(&tokens[1], line, "area-settings id")?,
            );
            push_i16(
                &mut payload,
                parse_i16(&tokens[2], line, "area-settings local set")?,
            );
            program.area = Some(payload);
        }
        Some(command) => {
            return Err(source_error(
                line,
                format!("unsupported top-level command '{command}'"),
            ));
        }
        None => {}
    }
    Ok(())
}

fn compile_source(
    source: &[u8],
    cancel: &impl Fn() -> bool,
) -> Result<Vec<Program>, AreaScriptError> {
    cancelled(cancel)?;
    if source.len() > MAX_AREA_SCRIPT_SOURCE_BYTES {
        return Err(AreaScriptError::SourceTooLarge);
    }
    let text =
        std::str::from_utf8(source).map_err(|_| source_error(1, "source must be valid UTF-8"))?;
    let mut programs = Vec::new();
    let mut seen = BTreeSet::new();
    let mut current: Option<ProgramBuilder> = None;
    for (index, raw_line) in text.lines().enumerate() {
        cancelled(cancel)?;
        let line_number = index + 1;
        let trimmed = raw_line.trim();
        if trimmed.is_empty()
            || trimmed.starts_with('#')
            || trimmed.starts_with(';')
            || trimmed.starts_with("//")
        {
            continue;
        }
        let indented = raw_line.chars().next().is_some_and(char::is_whitespace);
        let tokens = tokenize(trimmed, line_number)?;
        if tokens.first().is_some_and(|token| token == "Program") {
            if indented {
                return Err(source_error(line_number, "Program cannot be indented"));
            }
            require(&tokens, 2, line_number, "Program <id>")?;
            finish_program(&mut current, &mut programs, &mut seen, line_number)?;
            let id = parse_u16(&tokens[1], line_number, "program id")?;
            if id == u16::MAX {
                return Err(source_error(line_number, "program id 0xffff is reserved"));
            }
            current = Some(ProgramBuilder {
                id,
                ..ProgramBuilder::default()
            });
            continue;
        }
        let program = current
            .as_mut()
            .ok_or_else(|| source_error(line_number, "command appears before Program"))?;
        if indented {
            let area = program.area.as_mut().ok_or_else(|| {
                source_error(
                    line_number,
                    "indented command requires a preceding AreaSettings",
                )
            })?;
            compile_nested(area, &tokens, line_number)?;
        } else {
            compile_top_level(program, &tokens, line_number)?;
        }
    }
    finish_program(
        &mut current,
        &mut programs,
        &mut seen,
        text.lines().count().saturating_add(1),
    )?;
    if programs.is_empty() {
        return Err(source_error(1, "source does not declare any Program"));
    }
    Ok(programs)
}

fn parse_binary(bytes: &[u8], cancel: &impl Fn() -> bool) -> Result<Vec<Program>, AreaScriptError> {
    cancelled(cancel)?;
    if bytes.len() > MAX_AREA_SCRIPT_BYTES {
        return Err(AreaScriptError::BinaryTooLarge);
    }
    if bytes.len() < TERMINATOR.len() || !bytes.len().is_multiple_of(4) {
        return Err(AreaScriptError::InvalidBinary(
            "unaligned or truncated file",
        ));
    }
    let mut programs = Vec::new();
    let mut seen = BTreeSet::new();
    let mut offset = 0_usize;
    loop {
        cancelled(cancel)?;
        if offset.checked_add(4).is_none_or(|end| end > bytes.len()) {
            return Err(AreaScriptError::InvalidBinary("missing terminator"));
        }
        let id = u16::from_le_bytes([bytes[offset], bytes[offset + 1]]);
        let length = usize::from(u16::from_le_bytes([bytes[offset + 2], bytes[offset + 3]]));
        if id == u16::MAX {
            if length != 0 || offset + 4 != bytes.len() {
                return Err(AreaScriptError::InvalidBinary("invalid terminator"));
            }
            break;
        }
        if length < 4 || !length.is_multiple_of(4) {
            return Err(AreaScriptError::InvalidBinary("invalid program length"));
        }
        let end = offset
            .checked_add(length)
            .ok_or(AreaScriptError::InvalidBinary("program length overflow"))?;
        if end > bytes.len() {
            return Err(AreaScriptError::InvalidBinary("truncated program"));
        }
        if !seen.insert(id) {
            return Err(AreaScriptError::InvalidBinary("duplicate program id"));
        }
        programs.push(Program {
            id,
            body: bytes[offset + 4..end].to_vec(),
        });
        offset = end;
    }
    Ok(programs)
}

fn encode(programs: &[Program], cancel: &impl Fn() -> bool) -> Result<Vec<u8>, AreaScriptError> {
    let mut size = TERMINATOR.len();
    for program in programs {
        size = size
            .checked_add(program.body.len())
            .and_then(|value| value.checked_add(4))
            .ok_or(AreaScriptError::BinaryTooLarge)?;
        if size > MAX_AREA_SCRIPT_BYTES {
            return Err(AreaScriptError::BinaryTooLarge);
        }
    }
    let mut output = Vec::with_capacity(size);
    for program in programs {
        cancelled(cancel)?;
        let length = u16::try_from(program.body.len() + 4)
            .map_err(|_| AreaScriptError::InvalidBinary("program exceeds 65535 bytes"))?;
        push_u16(&mut output, program.id);
        push_u16(&mut output, length);
        output.extend_from_slice(&program.body);
    }
    output.extend_from_slice(&TERMINATOR);
    Ok(output)
}

/// Compiles one complete declarative source into an area-script binary.
pub fn compile_area_script(
    source: &[u8],
    cancel: &impl Fn() -> bool,
) -> Result<Vec<u8>, AreaScriptError> {
    let programs = compile_source(source, cancel)?;
    encode(&programs, cancel)
}

/// Replaces only programs declared by ordered patches and preserves every
/// undeclared original program byte-for-byte. Later sources have precedence.
pub fn patch_area_script(
    original: &[u8],
    sources: &[&[u8]],
    cancel: &impl Fn() -> bool,
) -> Result<Vec<u8>, AreaScriptError> {
    let mut programs = parse_binary(original, cancel)?;
    let mut positions = programs
        .iter()
        .enumerate()
        .map(|(index, program)| (program.id, index))
        .collect::<BTreeMap<_, _>>();
    for source in sources {
        for patch in compile_source(source, cancel)? {
            if let Some(position) = positions.get(&patch.id).copied() {
                programs[position] = patch;
            } else {
                positions.insert(patch.id, programs.len());
                programs.push(patch);
            }
        }
    }
    encode(&programs, cancel)
}

#[cfg(test)]
mod tests;
