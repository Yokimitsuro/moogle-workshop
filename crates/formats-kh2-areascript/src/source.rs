//! Separates a script into its programs.

use crate::error::{AreaScriptError, cancelled, source_error};
use crate::text::{parse_i16, parse_i32, require, strip_inline_comment, tokenize};
use crate::{MAX_AREA_SCRIPT_SOURCE_BYTES, Program, area_settings, commands};
use std::collections::BTreeSet;

/// A command whose values are in the next lines, with more space at the start.
struct Block {
    code: u16,
    payload: Vec<u8>,
}

const AREA_SETTINGS: u16 = 0x0c;
const IF_ENTRANCE: u16 = 0x1c;

struct ProgramBuilder {
    id: u16,
    body: Vec<u8>,
    block: Option<Block>,
}

impl ProgramBuilder {
    /// Adds the block that the last lines filled.
    fn close_block(&mut self, line: usize) -> Result<(), AreaScriptError> {
        match self.block.take() {
            Some(block) => commands::write(&mut self.body, block.code, &block.payload, line),
            None => Ok(()),
        }
    }

    fn add_line(&mut self, tokens: &[String], line: usize) -> Result<(), AreaScriptError> {
        self.close_block(line)?;
        let (code, payload) = match tokens.first().map(String::as_str) {
            Some("AreaSettings") => {
                require(tokens, 3, line, "AreaSettings <id> <local-set>")?;
                let id = parse_i16(&tokens[1], line, "area-settings id")?;
                let local_set = parse_i16(&tokens[2], line, "area-settings local set")?;
                let payload = [id.to_le_bytes(), local_set.to_le_bytes()].concat();
                (AREA_SETTINGS, payload)
            }
            Some("If") => {
                require(tokens, 3, line, "If Entrance <number>")?;
                if tokens[1] != "Entrance" {
                    return Err(source_error(line, "If requires the Entrance keyword"));
                }
                let entrance = parse_i32(&tokens[2], line, "entrance")?;
                (IF_ENTRANCE, entrance.to_le_bytes().to_vec())
            }
            _ => return commands::compile(&mut self.body, tokens, line),
        };
        self.block = Some(Block { code, payload });
        Ok(())
    }

    fn add_line_to_block(&mut self, tokens: &[String], line: usize) -> Result<(), AreaScriptError> {
        let Some(block) = &mut self.block else {
            return Err(source_error(
                line,
                "indented command requires a preceding AreaSettings or If",
            ));
        };
        if block.code == AREA_SETTINGS {
            return area_settings::compile(&mut block.payload, tokens, line);
        }
        if matches!(
            tokens.first().map(String::as_str),
            Some("If" | "AreaSettings")
        ) {
            return Err(source_error(
                line,
                "nested If and AreaSettings commands are not supported inside If",
            ));
        }
        commands::compile(&mut block.payload, tokens, line)
    }

    fn finish(self, line: usize) -> Result<Program, AreaScriptError> {
        if self.body.len() + 4 > usize::from(u16::MAX) {
            return Err(source_error(line, "program exceeds 65535 bytes"));
        }
        Ok(Program {
            id: self.id,
            body: self.body,
        })
    }
}

#[derive(Default)]
struct Programs {
    finished: Vec<Program>,
    ids: BTreeSet<u16>,
    current: Option<ProgramBuilder>,
}

impl Programs {
    fn start(&mut self, tokens: &[String], line: usize) -> Result<(), AreaScriptError> {
        require(tokens, 2, line, "Program <id>")?;
        self.finish_current(line)?;
        let id = parse_i16(&tokens[1], line, "program id")?;
        if id == -1 {
            return Err(source_error(line, "program id 0xffff is reserved"));
        }
        self.current = Some(ProgramBuilder {
            id: id as u16,
            body: Vec::new(),
            block: None,
        });
        Ok(())
    }

    fn finish_current(&mut self, line: usize) -> Result<(), AreaScriptError> {
        let Some(mut program) = self.current.take() else {
            return Ok(());
        };
        program.close_block(line)?;
        if !self.ids.insert(program.id) {
            return Err(source_error(
                line,
                format!("program {:#x} is declared more than once", program.id),
            ));
        }
        self.finished.push(program.finish(line)?);
        Ok(())
    }
}

pub(crate) fn compile(
    source: &[u8],
    cancel: &impl Fn() -> bool,
) -> Result<Vec<Program>, AreaScriptError> {
    cancelled(cancel)?;
    if source.len() > MAX_AREA_SCRIPT_SOURCE_BYTES {
        return Err(AreaScriptError::SourceTooLarge);
    }
    let text =
        std::str::from_utf8(source).map_err(|_| source_error(1, "source must be valid UTF-8"))?;
    let mut programs = Programs::default();
    let mut line = 1;
    for raw_line in text.lines() {
        cancelled(cancel)?;
        let code = strip_inline_comment(raw_line);
        let trimmed = code.trim();
        if !(trimmed.is_empty() || trimmed.starts_with(';') || trimmed.starts_with("//")) {
            let tokens = tokenize(trimmed, line)?;
            if tokens.first().is_some_and(|token| token == "Program") {
                programs.start(&tokens, line)?;
            } else {
                let program = programs.current.as_mut();
                let program =
                    program.ok_or_else(|| source_error(line, "command appears before Program"))?;
                if code.starts_with(char::is_whitespace) {
                    program.add_line_to_block(&tokens, line)?;
                } else {
                    program.add_line(&tokens, line)?;
                }
            }
        }
        line += 1;
    }
    programs.finish_current(line)?;
    if programs.finished.is_empty() {
        return Err(source_error(1, "source does not declare any Program"));
    }
    Ok(programs.finished)
}
