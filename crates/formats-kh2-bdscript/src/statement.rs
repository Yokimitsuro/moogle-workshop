//! What a line of a script can be.

use serde::Deserialize;
use serde_yaml_ng::Value as YamlValue;

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Header {
    #[serde(rename = "Name", default)]
    pub(super) name: String,
    #[serde(rename = "WorkSize", default)]
    pub(super) work_size: i32,
    #[serde(rename = "StackSize", default)]
    pub(super) stack_size: i32,
    #[serde(rename = "TempSize", default)]
    pub(super) temp_size: i32,
    #[serde(rename = "Triggers", default)]
    pub(super) triggers: Vec<Trigger>,
    #[serde(rename = "IsEmpty", default)]
    pub(super) is_empty: bool,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Trigger {
    #[serde(rename = "Key")]
    pub(super) key: i32,
    #[serde(rename = "Addr")]
    pub(super) address: YamlValue,
}

#[derive(Debug, Clone)]
pub(crate) struct Location {
    pub(super) source: String,
    pub(super) line: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Section {
    Text,
    Bss,
}

#[derive(Debug, Clone)]
pub(crate) enum DataValue {
    Scalar(String),
    Bytes(Vec<u8>),
}

#[derive(Debug, Clone)]
pub(crate) enum StatementKind {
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
pub(crate) struct Statement {
    pub(super) location: Location,
    pub(super) kind: StatementKind,
}

#[derive(Debug, Clone, Copy)]
pub(crate) enum LabelValue {
    Constant(i32),
    Code(i32),
    Bss(i32),
}
