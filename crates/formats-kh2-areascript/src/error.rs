//! What can be wrong in a script.

use thiserror::Error;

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

pub(crate) fn cancelled(cancel: &impl Fn() -> bool) -> Result<(), AreaScriptError> {
    if cancel() {
        Err(AreaScriptError::Cancelled)
    } else {
        Ok(())
    }
}

pub(crate) fn source_error(line: usize, message: impl Into<String>) -> AreaScriptError {
    AreaScriptError::InvalidSource {
        line,
        message: message.into(),
    }
}
