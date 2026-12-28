//! Decides where each part of the program goes.

use serde_yaml_ng::Value as YamlValue;
use std::collections::BTreeMap;

use crate::error::{BdScriptError, source_error};
use crate::instructions::{instruction, instruction_words};
use crate::limits::MAX_BINARY_BYTES;
use crate::statement::{Header, LabelValue, Location, Section, Statement, StatementKind};
use crate::values::{data_length, parse_integer, reserve_value};

/// Where every label is, and how much space the program needs.
pub(crate) struct Layout {
    pub(crate) labels: BTreeMap<String, LabelValue>,
    pub(crate) code_bytes: usize,
    pub(crate) bss_bytes: usize,
    section: Section,
}

pub(crate) fn layout(header: &Header, statements: &[Statement]) -> Result<Layout, BdScriptError> {
    let mut layout = Layout {
        labels: BTreeMap::new(),
        code_bytes: 36 + header.triggers.len() * 8,
        bss_bytes: 0,
        section: Section::Text,
    };
    // Constants can be used before the line that declares them.
    for statement in statements {
        if let StatementKind::Equ { name, value } = &statement.kind {
            let number = parse_integer(value)
                .ok_or_else(|| source_error(&statement.location, "equ requires an integer"))?;
            layout.add_label(name, LabelValue::Constant(number), &statement.location)?;
        }
    }
    for statement in statements {
        layout.add(statement)?;
        if layout.code_bytes > MAX_BINARY_BYTES || layout.bss_bytes > i32::MAX as usize {
            return Err(BdScriptError::BinaryTooLarge);
        }
    }
    layout.align();
    Ok(layout)
}

impl Layout {
    fn add(&mut self, statement: &Statement) -> Result<(), BdScriptError> {
        let location = &statement.location;
        match &statement.kind {
            StatementKind::Section(next) => self.section = *next,
            StatementKind::Equ { .. } => {}
            StatementKind::Label(name) => {
                self.align();
                let value = match self.section {
                    Section::Text => LabelValue::Code(position(self.code_bytes / 2)? - 8),
                    Section::Bss => LabelValue::Bss(position(self.bss_bytes)?),
                };
                self.add_label(name, value, location)?;
            }
            StatementKind::Bytes(values) => {
                self.only_in_text("static data is", location)?;
                self.reserve(Some(data_length(values)?))?;
            }
            StatementKind::Words(values) => {
                self.only_in_text("static data is", location)?;
                self.align();
                self.reserve(values.len().checked_mul(2))?;
            }
            StatementKind::ReserveBytes(value) => {
                self.reserve(Some(reserve_value(value, &self.labels, location)?))?;
            }
            StatementKind::ReserveWords(value) => {
                self.reserve(reserve_value(value, &self.labels, location)?.checked_mul(2))?;
            }
            StatementKind::Instruction { name, arguments } => {
                self.only_in_text("instructions are", location)?;
                let descriptor = instruction(name).ok_or_else(|| {
                    source_error(location, format!("unknown instruction '{name}'"))
                })?;
                let expected = descriptor.arguments.len();
                if arguments.len() != expected {
                    return Err(source_error(
                        location,
                        format!("instruction '{name}' expects {expected} arguments"),
                    ));
                }
                self.reserve(instruction_words(descriptor).checked_mul(2))?;
            }
        }
        Ok(())
    }

    fn add_label(
        &mut self,
        name: &str,
        value: LabelValue,
        location: &Location,
    ) -> Result<(), BdScriptError> {
        if self.labels.insert(name.to_owned(), value).is_some() {
            return Err(source_error(location, format!("duplicate label '{name}'")));
        }
        Ok(())
    }

    fn only_in_text(&self, what: &str, location: &Location) -> Result<(), BdScriptError> {
        match self.section {
            Section::Text => Ok(()),
            Section::Bss => Err(source_error(
                location,
                format!("{what} not allowed in .bss"),
            )),
        }
    }

    /// Adds space to the current section.
    fn reserve(&mut self, bytes: Option<usize>) -> Result<(), BdScriptError> {
        let total = match self.section {
            Section::Text => &mut self.code_bytes,
            Section::Bss => &mut self.bss_bytes,
        };
        *total = bytes
            .and_then(|bytes| total.checked_add(bytes))
            .ok_or(BdScriptError::BinaryTooLarge)?;
        Ok(())
    }

    /// Code and words start at an even position.
    fn align(&mut self) {
        self.code_bytes += self.code_bytes % 2;
    }
}

fn position(value: usize) -> Result<i32, BdScriptError> {
    i32::try_from(value).map_err(|_| BdScriptError::BinaryTooLarge)
}

pub(crate) fn yaml_scalar(value: &YamlValue) -> Option<String> {
    match value {
        YamlValue::String(value) => Some(value.clone()),
        YamlValue::Number(value) => Some(value.to_string()),
        _ => None,
    }
}
