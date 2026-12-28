//! What can be wrong in a script.

use thiserror::Error;

use crate::statement::Location;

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

pub(crate) fn source_error(location: &Location, message: impl Into<String>) -> BdScriptError {
    BdScriptError::InvalidSource {
        source_path: location.source.clone(),
        line: location.line,
        message: message.into(),
    }
}

pub(crate) fn check_cancel(cancel: &impl Fn() -> bool) -> Result<(), BdScriptError> {
    if cancel() {
        Err(BdScriptError::Cancelled)
    } else {
        Ok(())
    }
}
