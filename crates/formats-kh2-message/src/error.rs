//! What can be wrong in a list of messages or in its patch.

use thiserror::Error;

#[derive(Debug, Error, PartialEq, Eq)]
pub enum MessagePatchError {
    #[error("message list exceeds the bounded size limit")]
    FileTooLarge,
    #[error("message patch exceeds the bounded size limit")]
    PatchTooLarge,
    #[error("invalid message list: {0}")]
    InvalidFile(&'static str),
    #[error("invalid message patch: {0}")]
    InvalidPatch(String),
    #[error("message patch selects duplicate id {0}")]
    DuplicatePatchId(u32),
    #[error("message text contains unsupported character or command: {0}")]
    UnsupportedText(String),
    #[error("message patch cancelled")]
    Cancelled,
}

pub(crate) fn cancelled(cancel: &impl Fn() -> bool) -> Result<(), MessagePatchError> {
    if cancel() {
        Err(MessagePatchError::Cancelled)
    } else {
        Ok(())
    }
}
