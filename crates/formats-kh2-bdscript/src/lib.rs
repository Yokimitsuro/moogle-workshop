//! Independent, bounded assembler for the public KH2 BDX script format.

use serde::Deserialize;
use serde_yaml_ng::Value as YamlValue;
use std::collections::BTreeMap;
use std::path::{Component, Path, PathBuf};
use thiserror::Error;

pub const MAX_SOURCE_BYTES: usize = 2 * 1024 * 1024;
pub const MAX_TOTAL_SOURCE_BYTES: usize = 8 * 1024 * 1024;
pub const MAX_BINARY_BYTES: usize = 8 * 1024 * 1024;

const MAX_INCLUDE_DEPTH: usize = 32;
const MAX_INCLUDE_FILES: usize = 256;
const MAX_STATEMENTS: usize = 1_000_000;

#[derive(Debug, Error, PartialEq, Eq)]
pub enum BdScriptError {
    #[error("BDX script source exceeds the bounded size limit")]
    SourceTooLarge,
    #[error("BDX script includes exceed the bounded aggregate limit")]
    IncludesTooLarge,
    #[error("BDX script output exceeds the bounded size limit")]
    BinaryTooLarge,
    #[error("BDX script is not valid UTF-8")]
    InvalidUtf8,
    #[error("invalid BDX header: {0}")]
    InvalidHeader(String),
    #[error("invalid BDX script at {source_path}:{line}: {message}")]
    InvalidSource {
        source_path: String,
        line: usize,
        message: String,
    },
    #[error("unsafe BDX include '{0}'")]
    UnsafeInclude(String),
    #[error("unable to load BDX include '{path}': {message}")]
    IncludeLoad { path: String, message: String },
    #[error("cyclic BDX include '{0}'")]
    IncludeCycle(String),
    #[error("BDX script operation cancelled")]
    Cancelled,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Header {
    #[serde(rename = "Name", default)]
    name: String,
    #[serde(rename = "WorkSize", default)]
    work_size: i32,
    #[serde(rename = "StackSize", default)]
    stack_size: i32,
    #[serde(rename = "TempSize", default)]
    temp_size: i32,
    #[serde(rename = "Triggers", default)]
    triggers: Vec<Trigger>,
    #[serde(rename = "IsEmpty", default)]
    is_empty: bool,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Trigger {
    #[serde(rename = "Key")]
    key: i32,
    #[serde(rename = "Addr")]
    address: YamlValue,
}

#[derive(Debug, Clone)]
struct Location {
    source: String,
    line: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Section {
    Text,
    Bss,
}

#[derive(Debug, Clone)]
enum DataValue {
    Scalar(String),
    Bytes(Vec<u8>),
}

#[derive(Debug, Clone)]
enum StatementKind {
    Section(Section),
    Equ {
        name: String,
        value: String,
    },
    Label(String),
    Bytes(Vec<DataValue>),
    Words(Vec<String>),
    ReserveBytes(String),
    ReserveWords(String),
    Instruction {
        name: String,
        arguments: Vec<String>,
    },
}

#[derive(Debug, Clone)]
struct Statement {
    location: Location,
    kind: StatementKind,
}

#[derive(Debug, Clone, Copy)]
enum LabelValue {
    Constant(i32),
    Code(i32),
    Bss(i32),
}

#[derive(Debug, Clone, Copy)]
enum ArgumentKind {
    SmallSub,
    Immediate16,
    Relative16,
    Immediate32,
    Relative32,
    Float32,
}

#[derive(Debug, Clone, Copy)]
struct Instruction {
    opcode: u16,
    arguments: &'static [ArgumentKind],
}

const NONE: &[ArgumentKind] = &[];
const SMALL: &[ArgumentKind] = &[ArgumentKind::SmallSub];
const I16: &[ArgumentKind] = &[ArgumentKind::Immediate16];
const I16_I16: &[ArgumentKind] = &[ArgumentKind::Immediate16, ArgumentKind::Immediate16];
const REL16: &[ArgumentKind] = &[ArgumentKind::Relative16];
const SMALL_REL16: &[ArgumentKind] = &[ArgumentKind::SmallSub, ArgumentKind::Relative16];
const SMALL_I16: &[ArgumentKind] = &[ArgumentKind::SmallSub, ArgumentKind::Immediate16];
const I32: &[ArgumentKind] = &[ArgumentKind::Immediate32];
const SMALL_REL32: &[ArgumentKind] = &[ArgumentKind::SmallSub, ArgumentKind::Relative32];
const F32: &[ArgumentKind] = &[ArgumentKind::Float32];

fn instruction(name: &str) -> Option<Instruction> {
    let (opcode, arguments) = match name {
        "push" | "pushImm" => (0x0000, I32),
        "push.s" | "pushImmf" => (0x0010, F32),
        "push.sp" | "pushFromPSp" => (0x0020, I16),
        "push.wp" | "pushFromPWp" => (0x0060, I16),
        "push.sp.d" | "pushFromPSpVal" => (0x00a0, I16),
        "push.bd" | "pushFromPAi" => (0x00e0, I16),
        "push.d.sp" | "pushFromFSp" => (0x0030, I16),
        "push.d.wp" | "pushFromFWp" => (0x0070, I16),
        "push.d.sp.d" | "pushFromFSpVal" => (0x00b0, I16),
        "push.d.bd" | "pushFromFAi" => (0x00f0, I16),
        "pop.sp" | "popToSp" => (0x0001, I16),
        "pop.wp" | "popToWp" => (0x0041, I16),
        "pop.sp.d" | "popToSpVal" => (0x0081, I16),
        "pop.bd" | "popToAi" => (0x00c1, I16),
        "memcpy.sp" | "memcpyToSp" => (0x0002, I16_I16),
        "memcpy.wp" | "memcpyToWp" => (0x0042, I16_I16),
        "memcpy.sp.d" | "memcpyToSpVal" => (0x0082, I16_I16),
        "memcpy.bd" | "memcpyToSpAi" => (0x00c2, I16_I16),
        "push.d.pop" | "fetchValue" => (0x0003, I16),
        "memcpy" => (0x0004, SMALL),
        "cvt.w.s" | "citf" => (0x0005, NONE),
        "neg" => (0x0085, NONE),
        "not" | "inv" => (0x00c5, NONE),
        "seqz" | "eqz" => (0x0105, NONE),
        "abs" => (0x0145, NONE),
        "sltz" | "msb" => (0x0185, NONE),
        "slez" | "info" => (0x01c5, NONE),
        "snez" | "neqz" => (0x0245, NONE),
        "sgez" | "msbi" => (0x0285, NONE),
        "sgtz" | "ipos" => (0x02c5, NONE),
        "cvt.s.w" | "cfti" => (0x0055, NONE),
        "neg.s" | "negf" => (0x0095, NONE),
        "abs.s" | "absf" => (0x0155, NONE),
        "sltz.s" | "infzf" => (0x0195, NONE),
        "slez.s" | "infoezf" => (0x01d5, NONE),
        "seqz.s" | "eqzf" => (0x0215, NONE),
        "snez.s" | "neqzf" => (0x0255, NONE),
        "sgez.s" | "supoezf" => (0x0295, NONE),
        "sgtz.s" | "supzf" => (0x02d5, NONE),
        "add" => (0x0006, NONE),
        "sub" => (0x0046, NONE),
        "mul" => (0x0086, NONE),
        "div" => (0x00c6, NONE),
        "mod" => (0x0106, NONE),
        "and" => (0x0146, NONE),
        "or" => (0x0186, NONE),
        "xor" => (0x01c6, NONE),
        "sll" => (0x0206, NONE),
        "sra" => (0x0246, NONE),
        "land" | "eqzv" => (0x0286, NONE),
        "lor" | "neqzv" => (0x02c6, NONE),
        "add.s" | "addf" => (0x0016, NONE),
        "sub.s" | "subf" => (0x0056, NONE),
        "mul.s" | "mulf" => (0x0096, NONE),
        "div.s" | "divf" => (0x00d6, NONE),
        "mod.s" | "modf" => (0x0116, NONE),
        "b" | "jmp" => (0x0007, REL16),
        "beqz" | "jz" => (0x0047, REL16),
        "bnez" | "jnz" => (0x0087, REL16),
        "jal" | "gosub" => (0x0008, SMALL_REL16),
        "halt" => (0x0009, NONE),
        "exit" => (0x0049, NONE),
        "ret" => (0x0089, NONE),
        "drop" => (0x00c9, NONE),
        "dup" => (0x0149, NONE),
        "sin" => (0x0189, NONE),
        "cos" => (0x01c9, NONE),
        "degr" => (0x0209, NONE),
        "radd" => (0x0249, NONE),
        "syscall" => (0x000a, SMALL_I16),
        "jal32" | "gosub32" => (0x000b, SMALL_REL32),
        _ => return None,
    };
    Some(Instruction { opcode, arguments })
}

fn source_error(location: &Location, message: impl Into<String>) -> BdScriptError {
    BdScriptError::InvalidSource {
        source_path: location.source.clone(),
        line: location.line,
        message: message.into(),
    }
}

fn check_cancel(cancel: &impl Fn() -> bool) -> Result<(), BdScriptError> {
    if cancel() {
        Err(BdScriptError::Cancelled)
    } else {
        Ok(())
    }
}

fn split_document(bytes: &[u8]) -> Result<(Header, String), BdScriptError> {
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
    Ok((header, lines[second + 1..].join("\n")))
}

fn strip_comment(line: &str) -> &str {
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

fn split_values(input: &str, location: &Location) -> Result<Vec<String>, BdScriptError> {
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

fn valid_identifier(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 256
        && value.split('.').all(|part| {
            !part.is_empty()
                && part
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_')
        })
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

struct ParserState<'a, Loader, Cancel> {
    loader: &'a mut Loader,
    cancel: &'a Cancel,
    statements: Vec<Statement>,
    stack: Vec<String>,
    total_bytes: usize,
    file_count: usize,
}

impl<Loader, Cancel> ParserState<'_, Loader, Cancel>
where
    Loader: FnMut(&str) -> Result<Vec<u8>, String>,
    Cancel: Fn() -> bool,
{
    fn parse_file(&mut self, source: &str, text: &str) -> Result<(), BdScriptError> {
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
            if let Some((label, rest)) = line.split_once(':') {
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

fn parse_integer(value: &str) -> Option<i32> {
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

fn scalar_value(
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

fn reserve_value(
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

fn data_length(values: &[DataValue]) -> Result<usize, BdScriptError> {
    values.iter().try_fold(0_usize, |total, value| {
        total
            .checked_add(match value {
                DataValue::Scalar(_) => 1,
                DataValue::Bytes(bytes) => bytes.len(),
            })
            .ok_or(BdScriptError::BinaryTooLarge)
    })
}

fn instruction_words(instruction: Instruction) -> usize {
    1 + instruction
        .arguments
        .iter()
        .map(|argument| match argument {
            ArgumentKind::SmallSub => 0,
            ArgumentKind::Immediate16 | ArgumentKind::Relative16 => 1,
            ArgumentKind::Immediate32 | ArgumentKind::Relative32 | ArgumentKind::Float32 => 2,
        })
        .sum::<usize>()
}

fn layout(
    header: &Header,
    statements: &[Statement],
) -> Result<(BTreeMap<String, LabelValue>, usize, usize), BdScriptError> {
    let header_bytes = 36_usize
        .checked_add(
            header
                .triggers
                .len()
                .checked_mul(8)
                .ok_or(BdScriptError::BinaryTooLarge)?,
        )
        .ok_or(BdScriptError::BinaryTooLarge)?;
    let mut labels = BTreeMap::new();
    for statement in statements {
        if let StatementKind::Equ { name, value } = &statement.kind {
            let number = parse_integer(value)
                .ok_or_else(|| source_error(&statement.location, "equ requires an integer"))?;
            if labels
                .insert(name.clone(), LabelValue::Constant(number))
                .is_some()
            {
                return Err(source_error(
                    &statement.location,
                    format!("duplicate label '{name}'"),
                ));
            }
        }
    }
    let mut section = Section::Text;
    let mut code_bytes = header_bytes;
    let mut bss_bytes = 0_usize;
    for statement in statements {
        match &statement.kind {
            StatementKind::Section(next) => section = *next,
            StatementKind::Equ { .. } => {}
            StatementKind::Label(name) => {
                if code_bytes % 2 != 0 {
                    code_bytes = code_bytes
                        .checked_add(1)
                        .ok_or(BdScriptError::BinaryTooLarge)?;
                }
                let value = match section {
                    Section::Text => LabelValue::Code(
                        i32::try_from(code_bytes / 2).map_err(|_| BdScriptError::BinaryTooLarge)?
                            - 8,
                    ),
                    Section::Bss => LabelValue::Bss(
                        i32::try_from(bss_bytes).map_err(|_| BdScriptError::BinaryTooLarge)?,
                    ),
                };
                if labels.insert(name.clone(), value).is_some() {
                    return Err(source_error(
                        &statement.location,
                        format!("duplicate label '{name}'"),
                    ));
                }
            }
            StatementKind::Bytes(values) => match section {
                Section::Text => {
                    code_bytes = code_bytes
                        .checked_add(data_length(values)?)
                        .ok_or(BdScriptError::BinaryTooLarge)?
                }
                Section::Bss => {
                    return Err(source_error(
                        &statement.location,
                        "static data is not allowed in .bss",
                    ));
                }
            },
            StatementKind::Words(values) => match section {
                Section::Text => {
                    if code_bytes % 2 != 0 {
                        code_bytes += 1;
                    }
                    code_bytes = code_bytes
                        .checked_add(
                            values
                                .len()
                                .checked_mul(2)
                                .ok_or(BdScriptError::BinaryTooLarge)?,
                        )
                        .ok_or(BdScriptError::BinaryTooLarge)?;
                }
                Section::Bss => {
                    return Err(source_error(
                        &statement.location,
                        "static data is not allowed in .bss",
                    ));
                }
            },
            StatementKind::ReserveBytes(value) => {
                let count = reserve_value(value, &labels, &statement.location)?;
                match section {
                    Section::Text => {
                        code_bytes = code_bytes
                            .checked_add(count)
                            .ok_or(BdScriptError::BinaryTooLarge)?
                    }
                    Section::Bss => {
                        bss_bytes = bss_bytes
                            .checked_add(count)
                            .ok_or(BdScriptError::BinaryTooLarge)?
                    }
                }
            }
            StatementKind::ReserveWords(value) => {
                let count = reserve_value(value, &labels, &statement.location)?
                    .checked_mul(2)
                    .ok_or(BdScriptError::BinaryTooLarge)?;
                match section {
                    Section::Text => {
                        code_bytes = code_bytes
                            .checked_add(count)
                            .ok_or(BdScriptError::BinaryTooLarge)?
                    }
                    Section::Bss => {
                        bss_bytes = bss_bytes
                            .checked_add(count)
                            .ok_or(BdScriptError::BinaryTooLarge)?
                    }
                }
            }
            StatementKind::Instruction { name, arguments } => {
                if section != Section::Text {
                    return Err(source_error(
                        &statement.location,
                        "instructions are not allowed in .bss",
                    ));
                }
                let descriptor = instruction(name).ok_or_else(|| {
                    source_error(&statement.location, format!("unknown instruction '{name}'"))
                })?;
                if arguments.len() != descriptor.arguments.len() {
                    return Err(source_error(
                        &statement.location,
                        format!(
                            "instruction '{name}' expects {} arguments",
                            descriptor.arguments.len()
                        ),
                    ));
                }
                code_bytes = code_bytes
                    .checked_add(
                        instruction_words(descriptor)
                            .checked_mul(2)
                            .ok_or(BdScriptError::BinaryTooLarge)?,
                    )
                    .ok_or(BdScriptError::BinaryTooLarge)?;
            }
        }
        if code_bytes > MAX_BINARY_BYTES || bss_bytes > i32::MAX as usize {
            return Err(BdScriptError::BinaryTooLarge);
        }
    }
    if code_bytes % 2 != 0 {
        code_bytes += 1;
    }
    Ok((labels, code_bytes, bss_bytes))
}

fn yaml_scalar(value: &YamlValue) -> Option<String> {
    match value {
        YamlValue::String(value) => Some(value.clone()),
        YamlValue::Number(value) => Some(value.to_string()),
        _ => None,
    }
}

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

fn emit(
    header: &Header,
    statements: &[Statement],
    labels: &BTreeMap<String, LabelValue>,
    expected_size: usize,
    bss_bytes: usize,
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
    let mut output = Vec::with_capacity(expected_size);
    let mut name = [0_u8; 16];
    name[..header.name.len()].copy_from_slice(header.name.as_bytes());
    output.extend_from_slice(&name);
    push_i32(
        &mut output,
        header
            .work_size
            .max(i32::try_from(bss_bytes).map_err(|_| BdScriptError::BinaryTooLarge)?),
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
        let address = scalar_value(&scalar, labels, &location)?;
        if trigger.key == 0 && address == 0 {
            return Err(BdScriptError::InvalidHeader(
                "a trigger cannot equal the zero terminator".into(),
            ));
        }
        push_i32(&mut output, trigger.key);
        push_i32(&mut output, address);
    }
    output.extend_from_slice(&[0_u8; 8]);
    let mut section = Section::Text;
    for statement in statements {
        check_cancel(cancel)?;
        match &statement.kind {
            StatementKind::Section(next) => section = *next,
            StatementKind::Equ { .. } => {}
            StatementKind::Label(_) => align_word(&mut output),
            StatementKind::Bytes(values) if section == Section::Text => {
                for value in values {
                    match value {
                        DataValue::Bytes(bytes) => output.extend_from_slice(bytes),
                        DataValue::Scalar(value) => {
                            let value = checked_range(
                                scalar_value(value, labels, &statement.location)? as i64,
                                i8::MIN as i64,
                                u8::MAX as i64,
                                &statement.location,
                                "byte",
                            )?;
                            output.push(value as u8);
                        }
                    }
                }
            }
            StatementKind::Words(values) if section == Section::Text => {
                align_word(&mut output);
                for value in values {
                    let numeric = if let Some(number) = parse_integer(value) {
                        checked_range(
                            number as i64,
                            i16::MIN as i64,
                            u16::MAX as i64,
                            &statement.location,
                            "word",
                        )?
                    } else {
                        checked_range(
                            scalar_value(value, labels, &statement.location)? as i64,
                            -127,
                            255,
                            &statement.location,
                            "word label",
                        )?
                    };
                    push_u16(&mut output, numeric as u16);
                }
            }
            StatementKind::ReserveBytes(value) if section == Section::Text => {
                let count = reserve_value(value, labels, &statement.location)?;
                output.resize(
                    output
                        .len()
                        .checked_add(count)
                        .ok_or(BdScriptError::BinaryTooLarge)?,
                    0,
                );
            }
            StatementKind::ReserveWords(value) if section == Section::Text => {
                let count = reserve_value(value, labels, &statement.location)?
                    .checked_mul(2)
                    .ok_or(BdScriptError::BinaryTooLarge)?;
                output.resize(
                    output
                        .len()
                        .checked_add(count)
                        .ok_or(BdScriptError::BinaryTooLarge)?,
                    0,
                );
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
    if output.len() != expected_size {
        return Err(BdScriptError::InvalidHeader(
            "internal layout mismatch".into(),
        ));
    }
    Ok(output)
}

/// Compiles one BDX text document. Includes are resolved relative to the file
/// containing them and are supplied by the caller, which remains responsible
/// for confining reads to an owned repository.
pub fn compile_bdscript<Loader, Cancel>(
    main_path: &str,
    source: &[u8],
    mut load_include: Loader,
    cancel: &Cancel,
) -> Result<Vec<u8>, BdScriptError>
where
    Loader: FnMut(&str) -> Result<Vec<u8>, String>,
    Cancel: Fn() -> bool,
{
    check_cancel(cancel)?;
    let (header, body) = split_document(source)?;
    if header.is_empty && body.trim().is_empty() {
        return Ok(Vec::new());
    }
    let mut parser = ParserState {
        loader: &mut load_include,
        cancel,
        statements: Vec::new(),
        stack: Vec::new(),
        total_bytes: source.len(),
        file_count: 0,
    };
    parser.parse_file(main_path, &body)?;
    let (labels, output_size, bss_bytes) = layout(&header, &parser.statements)?;
    emit(
        &header,
        &parser.statements,
        &labels,
        output_size,
        bss_bytes,
        cancel,
    )
}

#[cfg(test)]
mod tests;
