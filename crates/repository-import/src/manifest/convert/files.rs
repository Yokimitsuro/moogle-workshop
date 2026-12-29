//! Files that are copied as they are, and scripts that are compiled.

use super::invalid;
use crate::error::ImportError;
use crate::manifest::actions::NativeAction;
use crate::manifest::schema::{Source, SourceOption};

pub(super) fn copy(source: &Source) -> Result<NativeAction, ImportError> {
    if !source.is_file_with(&[SourceOption::Type, SourceOption::Index]) {
        return Err(invalid(
            "A copy leaf must contain exactly one plain source path.",
        ));
    }
    let name = source.name.clone();
    Ok(if source.has_type("internal") {
        NativeAction::CopyOriginal(name)
    } else {
        NativeAction::Copy(name)
    })
}

pub(super) fn script(sources: &[Source]) -> Result<NativeAction, ImportError> {
    match sources {
        [script] if script.is_file_with(&[]) => Ok(NativeAction::BdScript(script.name.clone())),
        [_] => Err(invalid("A bdscript source must be one plain script file.")),
        _ => Err(invalid(
            "A bdscript operation requires exactly one script source.",
        )),
    }
}
