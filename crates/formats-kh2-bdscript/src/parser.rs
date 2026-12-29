//! Reads the lines of a script.

use std::path::{Component, Path, PathBuf};

use crate::error::{BdScriptError, check_cancel, source_error};
use crate::limits::{
    MAX_INCLUDE_DEPTH, MAX_INCLUDE_FILES, MAX_SOURCE_BYTES, MAX_STATEMENTS, MAX_TOTAL_SOURCE_BYTES,
};
use crate::statement::{DataValue, Header, Location, Section, Statement, StatementKind};
use crate::values::{split_values, strip_comment, valid_identifier};

pub(crate) fn split_document(bytes: &[u8]) -> Result<(Header, String), BdScriptError> {
    if bytes.len() > MAX_SOURCE_BYTES {
        return Err(BdScriptError::SourceTooLarge);
    }
    let text = std::str::from_utf8(bytes).map_err(|_| BdScriptError::InvalidUtf8)?;
    let normalized = text.replace("\r\n", "\n").replace('\r', "\n");
    let lines = normalized.split('\n').collect::<Vec<_>>();
    let first = lines
        .iter()
        .position(|line| line.trim() == "---")
        .ok_or_else(|| BdScriptError::InvalidHeader("missing opening delimiter".into()))?;
    let second = lines[first + 1..]
        .iter()
        .position(|line| line.trim() == "---")
        .map(|position| position + first + 1)
        .ok_or_else(|| BdScriptError::InvalidHeader("missing closing delimiter".into()))?;
    let header = serde_yaml_ng::from_str::<Header>(&lines[first + 1..second].join("\n"))
        .map_err(|error| BdScriptError::InvalidHeader(error.to_string()))?;
    // The empty lines keep the line numbers of the errors right.
    let body = lines[second + 1..].join("\n");
    Ok((header, "\n".repeat(second + 1) + &body))
}

fn parse_order(text: &str, location: &Location) -> Result<Option<StatementKind>, BdScriptError> {
    let text = text.trim();
    if text.is_empty() {
        return Ok(None);
    }
    if let Some(rest) = text.strip_prefix("section") {
        return Ok(Some(StatementKind::Section(match rest.trim() {
            ".text" => Section::Text,
            ".bss" => Section::Bss,
            _ => return Err(source_error(location, "section must be .text or .bss")),
        })));
    }
    if let Some(rest) = text
        .strip_prefix("db")
        .filter(|rest| rest.starts_with(char::is_whitespace))
    {
        let values = split_values(rest.trim(), location)?
            .into_iter()
            .map(|value| {
                if value.starts_with('\'') && value.ends_with('\'') {
                    let body = &value[1..value.len() - 1];
                    if !body.is_ascii() {
                        return Err(source_error(location, "db strings must be ASCII"));
                    }
                    Ok(DataValue::Bytes(body.as_bytes().to_vec()))
                } else {
                    Ok(DataValue::Scalar(value))
                }
            })
            .collect::<Result<Vec<_>, _>>()?;
        return Ok(Some(StatementKind::Bytes(values)));
    }
    if let Some(rest) = text
        .strip_prefix("dw")
        .filter(|rest| rest.starts_with(char::is_whitespace))
    {
        return Ok(Some(StatementKind::Words(split_values(
            rest.trim(),
            location,
        )?)));
    }
    if let Some(rest) = text
        .strip_prefix("resb")
        .filter(|rest| rest.starts_with(char::is_whitespace))
    {
        let values = split_values(rest.trim(), location)?;
        if values.len() != 1 {
            return Err(source_error(location, "resb requires one value"));
        }
        return Ok(Some(StatementKind::ReserveBytes(values[0].clone())));
    }
    if let Some(rest) = text
        .strip_prefix("resw")
        .filter(|rest| rest.starts_with(char::is_whitespace))
    {
        let values = split_values(rest.trim(), location)?;
        if values.len() != 1 {
            return Err(source_error(location, "resw requires one value"));
        }
        return Ok(Some(StatementKind::ReserveWords(values[0].clone())));
    }
    let (name, rest) = text
        .split_once(char::is_whitespace)
        .map_or((text, ""), |(name, rest)| (name, rest.trim()));
    if !valid_identifier(name) {
        return Err(source_error(location, "invalid instruction name"));
    }
    Ok(Some(StatementKind::Instruction {
        name: name.to_owned(),
        arguments: if rest.is_empty() {
            Vec::new()
        } else {
            split_values(rest, location)?
        },
    }))
}

fn resolve_include(current: &str, include: &str) -> Result<String, BdScriptError> {
    if include.is_empty()
        || include.contains('\\')
        || include.contains(':')
        || include.contains('\0')
    {
        return Err(BdScriptError::UnsafeInclude(include.to_owned()));
    }
    let candidate = Path::new(current)
        .parent()
        .unwrap_or_else(|| Path::new(""))
        .join(include);
    let mut normalized = PathBuf::new();
    for component in candidate.components() {
        match component {
            Component::Normal(part) => normalized.push(part),
            Component::CurDir => {}
            Component::ParentDir => {
                if !normalized.pop() {
                    return Err(BdScriptError::UnsafeInclude(include.to_owned()));
                }
            }
            _ => return Err(BdScriptError::UnsafeInclude(include.to_owned())),
        }
    }
    let result = normalized.to_string_lossy().replace('\\', "/");
    if result.is_empty() || result.len() > 4096 {
        return Err(BdScriptError::UnsafeInclude(include.to_owned()));
    }
    Ok(result)
}

pub(crate) struct ParserState<'a, Loader, Cancel> {
    pub(super) loader: &'a mut Loader,
    pub(super) cancel: &'a Cancel,
    pub(super) statements: Vec<Statement>,
    pub(super) stack: Vec<String>,
    pub(super) total_bytes: usize,
    pub(super) file_count: usize,
}

impl<Loader, Cancel> ParserState<'_, Loader, Cancel>
where
    Loader: FnMut(&str) -> Result<Vec<u8>, String>,
    Cancel: Fn() -> bool,
{
    pub(super) fn parse_file(&mut self, source: &str, text: &str) -> Result<(), BdScriptError> {
        check_cancel(self.cancel)?;
        if self
            .stack
            .iter()
            .any(|entry| entry.eq_ignore_ascii_case(source))
        {
            return Err(BdScriptError::IncludeCycle(source.to_owned()));
        }
        if self.stack.len() >= MAX_INCLUDE_DEPTH || self.file_count >= MAX_INCLUDE_FILES {
            return Err(BdScriptError::IncludesTooLarge);
        }
        self.stack.push(source.to_owned());
        self.file_count += 1;
        for (line_index, raw_line) in text.lines().enumerate() {
            check_cancel(self.cancel)?;
            let location = Location {
                source: source.to_owned(),
                line: line_index + 1,
            };
            let mut line = strip_comment(raw_line).trim();
            if line.is_empty() {
                continue;
            }
            if let Some(rest) = line.strip_prefix("%include") {
                let value = rest.trim();
                if value.len() < 2 || !value.starts_with('"') || !value.ends_with('"') {
                    return Err(source_error(&location, "%include requires one quoted path"));
                }
                let include = resolve_include(source, &value[1..value.len() - 1])?;
                let bytes =
                    (self.loader)(&include).map_err(|message| BdScriptError::IncludeLoad {
                        path: include.clone(),
                        message,
                    })?;
                if bytes.len() > MAX_SOURCE_BYTES {
                    return Err(BdScriptError::SourceTooLarge);
                }
                self.total_bytes = self
                    .total_bytes
                    .checked_add(bytes.len())
                    .ok_or(BdScriptError::IncludesTooLarge)?;
                if self.total_bytes > MAX_TOTAL_SOURCE_BYTES {
                    return Err(BdScriptError::IncludesTooLarge);
                }
                let included =
                    std::str::from_utf8(&bytes).map_err(|_| BdScriptError::InvalidUtf8)?;
                self.parse_file(&include, included)?;
                continue;
            }
            // A colon inside a text is not a label.
            let label = line
                .split_once(':')
                .filter(|(label, _)| !label.contains('\''));
            if let Some((label, rest)) = label {
                let label = label.trim();
                if !valid_identifier(label) {
                    return Err(source_error(&location, "invalid label"));
                }
                self.push(Statement {
                    location: location.clone(),
                    kind: StatementKind::Label(label.to_owned()),
                })?;
                line = rest.trim();
                if line.is_empty() {
                    continue;
                }
            }
            let words = line.split_whitespace().collect::<Vec<_>>();
            if words.len() == 3 && words[1] == "equ" {
                if !valid_identifier(words[0]) {
                    return Err(source_error(&location, "invalid constant name"));
                }
                self.push(Statement {
                    location,
                    kind: StatementKind::Equ {
                        name: words[0].to_owned(),
                        value: words[2].to_owned(),
                    },
                })?;
            } else if let Some(kind) = parse_order(line, &location)? {
                self.push(Statement { location, kind })?;
            }
        }
        self.stack.pop();
        Ok(())
    }

    fn push(&mut self, statement: Statement) -> Result<(), BdScriptError> {
        if self.statements.len() >= MAX_STATEMENTS {
            return Err(BdScriptError::SourceTooLarge);
        }
        self.statements.push(statement);
        Ok(())
    }
}
