//! Changes the texts of KH2.

mod commands;
mod error;
mod european;
mod japanese_system;
mod list;
mod patch;
#[cfg(test)]
mod tests;
mod text;

use error::cancelled;
use std::collections::BTreeSet;

pub use error::MessagePatchError;

/// The largest file with messages.
pub const MAX_MESSAGE_FILE_BYTES: usize = 64 * 1024 * 1024;
/// The largest patch.
pub const MAX_PATCH_BYTES: usize = 4 * 1024 * 1024;

/// Which text of the patch is used.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MessageLanguage {
    English,
    French,
    German,
    Italian,
    Spanish,
    Japanese,
}

/// Replaces or adds the messages of a patch that have a text in this language. The rest stay as
/// they were. The file is written again, in the order of the ids.
pub fn patch_system_messages(
    original: &[u8],
    patch_yaml: &[u8],
    language: MessageLanguage,
    cancel: &impl Fn() -> bool,
) -> Result<Vec<u8>, MessagePatchError> {
    let mut messages = list::read(original, language, cancel)?;
    let mut has_language = false;
    let mut ids = BTreeSet::new();
    for edit in patch::read(patch_yaml)? {
        cancelled(cancel)?;
        let id = edit.id.0;
        if !ids.insert(id) {
            return Err(MessagePatchError::DuplicatePatchId(id));
        }
        if let Some(text) = edit.text(language) {
            messages.insert(id, text::encode_text(text, language)?);
            has_language = true;
        }
    }
    if !has_language {
        return Err(MessagePatchError::InvalidPatch(
            "no message contains the selected language".into(),
        ));
    }
    list::write(&messages, cancel)
}
