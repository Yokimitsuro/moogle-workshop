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
    conditional: Option<ConditionalBuilder>,
}

#[derive(Debug)]
struct ConditionalBuilder {
    entrance: i32,
    body: Vec<u8>,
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

fn push_i32(output: &mut Vec<u8>, value: i32) {
    output.extend_from_slice(&value.to_le_bytes());
}

fn parse_i16(value: &str, line: usize, field: &str) -> Result<i16, AreaScriptError> {
    parse_i32(value, line, field).and_then(|value| {
        i16::try_from(value)
            .map_err(|_| source_error(line, format!("{field} must be a signed 16-bit integer")))
    })
}

fn parse_i32(value: &str, line: usize, field: &str) -> Result<i32, AreaScriptError> {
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

fn fixed_ascii(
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

fn strip_inline_comment(line: &str) -> &str {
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

fn flush_conditional(program: &mut ProgramBuilder, line: usize) -> Result<(), AreaScriptError> {
    if let Some(conditional) = program.conditional.take() {
        let mut payload = Vec::with_capacity(4 + conditional.body.len());
        push_i32(&mut payload, conditional.entrance);
        payload.extend_from_slice(&conditional.body);
        emit_command(&mut program.body, 0x1c, &payload, line)?;
    }
    Ok(())
}

fn flush_pending(program: &mut ProgramBuilder, line: usize) -> Result<(), AreaScriptError> {
    flush_area(program, line)?;
    flush_conditional(program, line)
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
    flush_pending(&mut program, line)?;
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
            push_i16(area, parse_i16(&tokens[1], line, "progress flag")?);
        }
        Some("SetEvent") => {
            require(tokens, 4, line, "SetEvent \"<event>\" Type <type>")?;
            if tokens[2] != "Type" {
                return Err(source_error(line, "SetEvent requires the Type keyword"));
            }
            push_u16(area, 0);
            push_i16(area, parse_i16(&tokens[3], line, "event type")?);
            area.extend_from_slice(&fixed_ascii(&tokens[1], 4, line, "event", true)?);
        }
        Some("SetMenuFlag") => {
            require(tokens, 2, line, "SetMenuFlag <value>")?;
            push_u16(area, 0x03);
            push_i16(area, parse_i16(&tokens[1], line, "menu flag")?);
        }
        Some("SetMember") => {
            require(tokens, 2, line, "SetMember <value>")?;
            push_u16(area, 0x04);
            push_i16(area, parse_i16(&tokens[1], line, "member value")?);
        }
        Some("SetPartyMenu") => {
            require(tokens, 2, line, "SetPartyMenu <value>")?;
            push_u16(area, 0x07);
            push_i16(area, parse_i16(&tokens[1], line, "party-menu value")?);
        }
        Some("SetUnk05") => {
            require(tokens, 2, line, "SetUnk05 <value>")?;
            push_u16(area, 0x05);
            push_i16(area, parse_i16(&tokens[1], line, "SetUnk05 value")?);
        }
        Some("SetInventory") => {
            if tokens.len() < 2 {
                return Err(source_error(
                    line,
                    "expected SetInventory <item> [item ...]",
                ));
            }
            let count = i16::try_from(tokens.len() - 1)
                .map_err(|_| source_error(line, "SetInventory contains too many items"))?;
            push_u16(area, 0x06);
            push_i16(area, count);
            for item in &tokens[1..] {
                push_i32(area, parse_i32(item, line, "inventory item")?);
            }
        }
        Some("SetUnkFlag") => {
            require(tokens, 1, line, "SetUnkFlag")?;
            push_u16(area, 0x08);
        }
        Some("SetJump") => {
            if !(tokens.len() - 1).is_multiple_of(2) {
                return Err(source_error(
                    line,
                    "SetJump options must be declared as <name> <value> pairs",
                ));
            }
            let worlds = [
                "ZZ", "ES", "TT", "DI", "HB", "BB", "HE", "AL", "MU", "PO", "LK", "LM", "DC", "WI",
                "NM", "WM", "CA", "TR", "EH",
            ];
            let mut jump_type = 0_i16;
            let mut world = 0_i16;
            let mut area_id = 0_i16;
            let mut entrance = 0_i16;
            let mut local_set = 0_i16;
            let mut fade_type = 0_i16;
            let mut seen = BTreeSet::new();
            for pair in tokens[1..].as_chunks::<2>().0 {
                let keyword = pair[0].as_str();
                if !seen.insert(keyword) {
                    return Err(source_error(
                        line,
                        format!("SetJump option '{keyword}' is declared more than once"),
                    ));
                }
                match keyword {
                    "Type" => jump_type = parse_i16(&pair[1], line, "jump type")?,
                    "World" => {
                        world = worlds
                            .iter()
                            .position(|candidate| candidate.eq_ignore_ascii_case(&pair[1]))
                            .and_then(|value| i16::try_from(value).ok())
                            .ok_or_else(|| source_error(line, "unknown world identifier"))?;
                    }
                    "Area" => area_id = parse_i16(&pair[1], line, "area")?,
                    "Entrance" => entrance = parse_i16(&pair[1], line, "entrance")?,
                    "LocalSet" => local_set = parse_i16(&pair[1], line, "local set")?,
                    "FadeType" => fade_type = parse_i16(&pair[1], line, "fade type")?,
                    _ => {
                        return Err(source_error(
                            line,
                            format!("unsupported SetJump option '{keyword}'"),
                        ));
                    }
                }
            }
            push_u16(area, 0x01);
            push_i16(area, 0);
            push_i16(area, jump_type);
            push_i16(area, world);
            push_i16(area, area_id);
            push_i16(area, entrance);
            push_i16(area, local_set);
            push_i16(area, fade_type);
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

fn emit_i32_command(
    output: &mut Vec<u8>,
    opcode: u16,
    token: &str,
    line: usize,
    field: &str,
) -> Result<(), AreaScriptError> {
    let mut payload = Vec::with_capacity(4);
    push_i32(&mut payload, parse_i32(token, line, field)?);
    emit_command(output, opcode, &payload, line)
}

fn emit_two_i32_command(
    output: &mut Vec<u8>,
    opcode: u16,
    first: &str,
    second: &str,
    line: usize,
    field: &str,
) -> Result<(), AreaScriptError> {
    let mut payload = Vec::with_capacity(8);
    push_i32(&mut payload, parse_i32(first, line, field)?);
    push_i32(&mut payload, parse_i32(second, line, field)?);
    emit_command(output, opcode, &payload, line)
}

fn compile_top_level(
    program: &mut ProgramBuilder,
    tokens: &[String],
    line: usize,
) -> Result<(), AreaScriptError> {
    flush_pending(program, line)?;
    match tokens.first().map(String::as_str) {
        Some("Party") => {
            require(tokens, 2, line, "Party <party-layout>")?;
            let value = match tokens[1].as_str() {
                "NO_FRIEND" => 0,
                "DEFAULT" => 1,
                "W_FRIEND" => 2,
                "W_FRIEND_IN" => 3,
                "W_FRIEND_FIX" => 4,
                "W_FRIEND_ONLY" => 5,
                "DONALD_ONLY" => 6,
                _ => {
                    return Err(source_error(line, "unknown Party layout"));
                }
            };
            emit_command(&mut program.body, 0x0f, &[value, 0, 0, 0], line)?;
        }
        Some("Bgm") => {
            require(tokens, 3, line, "Bgm <primary|Default> <secondary|Default>")?;
            let primary = if tokens[1] == "Default" {
                0
            } else {
                parse_i16(&tokens[1], line, "primary BGM")?
            };
            let secondary = if tokens[2] == "Default" {
                0
            } else {
                parse_i16(&tokens[2], line, "secondary BGM")?
            };
            let mut payload = Vec::with_capacity(4);
            push_i16(&mut payload, primary);
            push_i16(&mut payload, secondary);
            emit_command(&mut program.body, 0x10, &payload, line)?;
        }
        Some("Bar" | "Layout") => {
            require(tokens, 2, line, "Bar \"<path>\"")?;
            let payload = fixed_ascii(&tokens[1], 32, line, "layout", false)?;
            emit_command(&mut program.body, 0x16, &payload, line)?;
        }
        Some("MapScript") => {
            require(tokens, 2, line, "MapScript <id>")?;
            let mut payload = Vec::with_capacity(4);
            push_i32(&mut payload, parse_i32(&tokens[1], line, "map script")?);
            emit_command(&mut program.body, 0x0a, &payload, line)?;
        }
        Some("Capacity") => {
            require(tokens, 2, line, "Capacity <value>")?;
            let mut payload = Vec::with_capacity(4);
            push_i32(&mut payload, parse_i32(&tokens[1], line, "capacity")?);
            emit_command(&mut program.body, 0x04, &payload, line)?;
        }
        Some("Spawn") => {
            require(tokens, 2, line, "Spawn \"<name>\"")?;
            let payload = fixed_ascii(&tokens[1], 4, line, "spawn name", true)?;
            emit_command(&mut program.body, 0, &payload, line)?;
        }
        Some("MapVisibility") => {
            require(tokens, 3, line, "MapVisibility <flags-1> <flags-2>")?;
            emit_two_i32_command(
                &mut program.body,
                0x01,
                &tokens[1],
                &tokens[2],
                line,
                "map-visibility flag",
            )?;
        }
        Some("RandomSpawn") => {
            if tokens.len() < 2 {
                return Err(source_error(
                    line,
                    "expected RandomSpawn \"<name>\" [\"<name>\" ...]",
                ));
            }
            let mut payload = Vec::with_capacity((tokens.len() - 1) * 4);
            for name in &tokens[1..] {
                payload.extend_from_slice(&fixed_ascii(name, 4, line, "random spawn name", true)?);
            }
            emit_command(&mut program.body, 0x02, &payload, line)?;
        }
        Some("CasualSpawn") => {
            require(tokens, 3, line, "CasualSpawn <chance> \"<name>\"")?;
            let mut payload = Vec::with_capacity(8);
            push_i32(
                &mut payload,
                parse_i32(&tokens[1], line, "casual-spawn chance")?,
            );
            payload.extend_from_slice(&fixed_ascii(
                &tokens[2],
                4,
                line,
                "casual spawn name",
                true,
            )?);
            emit_command(&mut program.body, 0x03, &payload, line)?;
        }
        Some("AllocEnemy") => {
            require(tokens, 2, line, "AllocEnemy <value>")?;
            emit_i32_command(
                &mut program.body,
                0x05,
                &tokens[1],
                line,
                "enemy allocation",
            )?;
        }
        Some("EnemyHistoryDepth" | "Unk06") => {
            require(tokens, 2, line, "EnemyHistoryDepth <value>")?;
            emit_i32_command(
                &mut program.body,
                0x06,
                &tokens[1],
                line,
                "enemy history depth",
            )?;
        }
        Some("GimmickHistoryDepth" | "Unk07") => {
            require(tokens, 2, line, "GimmickHistoryDepth <value>")?;
            emit_i32_command(
                &mut program.body,
                0x07,
                &tokens[1],
                line,
                "gimmick history depth",
            )?;
        }
        Some("SpawnAlt") => {
            require(tokens, 2, line, "SpawnAlt \"<name>\"")?;
            let payload = fixed_ascii(&tokens[1], 4, line, "alternate spawn name", true)?;
            emit_command(&mut program.body, 0x09, &payload, line)?;
        }
        Some("BarrierFlag") => {
            require(tokens, 3, line, "BarrierFlag <value-1> <value-2>")?;
            emit_two_i32_command(
                &mut program.body,
                0x0b,
                &tokens[1],
                &tokens[2],
                line,
                "barrier flag",
            )?;
        }
        Some("NaviMap" | "Unk0e") => {
            require(tokens, 2, line, "NaviMap <value>")?;
            emit_i32_command(&mut program.body, 0x0e, &tokens[1], line, "navigation map")?;
        }
        Some("StatusFlag3") => {
            require(tokens, 1, line, "StatusFlag3")?;
            emit_command(&mut program.body, 0x14, &[], line)?;
        }
        Some("Mission") => {
            require(tokens, 3, line, "Mission <id> \"<name>\"")?;
            let mut payload = Vec::with_capacity(36);
            push_i32(&mut payload, parse_i32(&tokens[1], line, "mission id")?);
            payload.extend_from_slice(&fixed_ascii(&tokens[2], 32, line, "mission name", false)?);
            emit_command(&mut program.body, 0x15, &payload, line)?;
        }
        Some("MsgWall") => {
            require(tokens, 2, line, "MsgWall <message-id>")?;
            emit_i32_command(&mut program.body, 0x11, &tokens[1], line, "wall message id")?;
        }
        Some("AllocPacket") => {
            require(tokens, 2, line, "AllocPacket <value>")?;
            emit_i32_command(
                &mut program.body,
                0x12,
                &tokens[1],
                line,
                "packet allocation",
            )?;
        }
        Some("Camera") => {
            require(tokens, 2, line, "Camera <mode>")?;
            emit_i32_command(&mut program.body, 0x13, &tokens[1], line, "camera mode")?;
        }
        Some("StatusFlag5") => {
            require(tokens, 1, line, "StatusFlag5")?;
            emit_command(&mut program.body, 0x17, &[], line)?;
        }
        Some("AllocEffect") => {
            require(tokens, 3, line, "AllocEffect <value-1> <value-2>")?;
            emit_two_i32_command(
                &mut program.body,
                0x18,
                &tokens[1],
                &tokens[2],
                line,
                "effect allocation",
            )?;
        }
        Some("Progress") => {
            require(tokens, 2, line, "Progress <flag>")?;
            emit_i32_command(&mut program.body, 0x19, &tokens[1], line, "progress flag")?;
        }
        Some("VisibilityOn") => {
            require(tokens, 2, line, "VisibilityOn <value>")?;
            emit_i32_command(
                &mut program.body,
                0x1a,
                &tokens[1],
                line,
                "visibility-on value",
            )?;
        }
        Some("VisibilityOff") => {
            require(tokens, 2, line, "VisibilityOff <value>")?;
            emit_i32_command(
                &mut program.body,
                0x1b,
                &tokens[1],
                line,
                "visibility-off value",
            )?;
        }
        Some("BattleLevel") => {
            require(tokens, 2, line, "BattleLevel <value>")?;
            let mut payload = Vec::with_capacity(4);
            push_i32(&mut payload, parse_i32(&tokens[1], line, "battle level")?);
            emit_command(&mut program.body, 0x1e, &payload, line)?;
        }
        Some("Recov" | "Unk1d") => {
            require(tokens, 2, line, "Recov <value>")?;
            let mut payload = Vec::with_capacity(4);
            push_i32(&mut payload, parse_i32(&tokens[1], line, "recovery value")?);
            emit_command(&mut program.body, 0x1d, &payload, line)?;
        }
        Some("Gacha" | "Unk1f") => {
            require(tokens, 2, line, "Gacha \"<name>\"")?;
            let payload = fixed_ascii(&tokens[1], 4, line, "gacha name", true)?;
            emit_command(&mut program.body, 0x1f, &payload, line)?;
        }
        Some("AreaSettings") => {
            require(tokens, 3, line, "AreaSettings <id> <local-set>")?;
            let mut payload = Vec::new();
            push_i16(
                &mut payload,
                parse_i16(&tokens[1], line, "area-settings id")?,
            );
            push_i16(
                &mut payload,
                parse_i16(&tokens[2], line, "area-settings local set")?,
            );
            program.area = Some(payload);
        }
        Some("If") => {
            require(tokens, 3, line, "If Entrance <number>")?;
            if tokens[1] != "Entrance" {
                return Err(source_error(line, "If requires the Entrance keyword"));
            }
            program.conditional = Some(ConditionalBuilder {
                entrance: parse_i32(&tokens[2], line, "entrance")?,
                body: Vec::new(),
            });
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
        let code = strip_inline_comment(raw_line);
        let trimmed = code.trim();
        if trimmed.is_empty()
            || trimmed.starts_with('#')
            || trimmed.starts_with(';')
            || trimmed.starts_with("//")
        {
            continue;
        }
        let indented = code.chars().next().is_some_and(char::is_whitespace);
        let tokens = tokenize(trimmed, line_number)?;
        if tokens.first().is_some_and(|token| token == "Program") {
            require(&tokens, 2, line_number, "Program <id>")?;
            finish_program(&mut current, &mut programs, &mut seen, line_number)?;
            let id = parse_i16(&tokens[1], line_number, "program id")?;
            if id == -1 {
                return Err(source_error(line_number, "program id 0xffff is reserved"));
            }
            current = Some(ProgramBuilder {
                id: id as u16,
                ..ProgramBuilder::default()
            });
            continue;
        }
        let program = current
            .as_mut()
            .ok_or_else(|| source_error(line_number, "command appears before Program"))?;
        if indented {
            if let Some(area) = program.area.as_mut() {
                compile_nested(area, &tokens, line_number)?;
            } else if let Some(conditional) = program.conditional.as_mut() {
                if tokens
                    .first()
                    .is_some_and(|command| command == "If" || command == "AreaSettings")
                {
                    return Err(source_error(
                        line_number,
                        "nested If and AreaSettings commands are not supported inside If",
                    ));
                }
                let mut nested = ProgramBuilder::default();
                compile_top_level(&mut nested, &tokens, line_number)?;
                flush_pending(&mut nested, line_number)?;
                conditional.body.extend_from_slice(&nested.body);
            } else {
                return Err(source_error(
                    line_number,
                    "indented command requires a preceding AreaSettings or If",
                ));
            }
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
