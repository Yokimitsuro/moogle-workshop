//! Changes to the data tables, the texts and the maps of the games.

use super::invalid;
use crate::error::ImportError;
use crate::manifest::actions::NativeAction;
use crate::manifest::schema::{Source, SourceOption};
use crate::manifest::tables::{
    NativeListPatchKind, NativeMessageLanguage, NativeSynthesisPatchKind,
};

/// A table inside an archive.
pub(super) fn list(entry: &Source) -> Result<NativeAction, ImportError> {
    let mut table = None;
    for patch in &entry.source {
        if !patch.is_file_with(&[SourceOption::Type]) {
            return Err(invalid("A list patch source must be one plain YAML file."));
        }
        let kind = list_kind(patch)?;
        if *table.get_or_insert(kind) != kind {
            return Err(invalid("A list patch cannot mix table types."));
        }
    }
    let kind = table.filter(|_| entry.has_type("list")).ok_or_else(|| {
        invalid("A list patch requires a source and an archive entry type of List.")
    })?;
    Ok(NativeAction::ListPatch {
        kind,
        sources: names(&entry.source),
    })
}

/// A table that is a file of its own.
pub(super) fn root_list(sources: &[Source]) -> Result<NativeAction, ImportError> {
    let mut table = None;
    for patch in sources {
        if !patch.is_file_with(&[SourceOption::Type]) {
            return Err(invalid(
                "A root list patch source must be one plain declarative file.",
            ));
        }
        let kind = list_kind(patch)?;
        if !matches!(
            kind,
            NativeListPatchKind::ObjectEntry
                | NativeListPatchKind::Selection
                | NativeListPatchKind::Jigsaw
        ) {
            return Err(ImportError::UnsupportedMethod(format!(
                "root-listpatch/{}",
                patch.kind.as_deref().unwrap_or("unknown")
            )));
        }
        if *table.get_or_insert(kind) != kind {
            return Err(invalid("A root list patch cannot mix table types."));
        }
    }
    let kind = table
        .ok_or_else(|| invalid("A root list patch requires at least one declarative source."))?;
    Ok(NativeAction::RootListPatch {
        kind,
        sources: names(sources),
    })
}

fn list_kind(patch: &Source) -> Result<NativeListPatchKind, ImportError> {
    let kind = patch
        .kind
        .as_deref()
        .ok_or_else(|| invalid("A list patch source must declare its table type."))?;
    NativeListPatchKind::parse(kind).ok_or_else(|| {
        ImportError::UnsupportedMethod(format!("listpatch/{}", kind.to_ascii_lowercase()))
    })
}

pub(super) fn kh1_ard(sources: &[Source]) -> Result<NativeAction, ImportError> {
    if sources.is_empty() {
        return Err(invalid(
            "A KH1 ARD resource patch requires at least one YAML source.",
        ));
    }
    if !sources.iter().all(|source| source.is_file_with(&[])) {
        return Err(invalid(
            "A KH1 ARD resource patch source must be one plain YAML file.",
        ));
    }
    Ok(NativeAction::Kh1ArdResource {
        sources: names(sources),
    })
}

pub(super) fn message(entry: &Source) -> Result<NativeAction, ImportError> {
    let mut language = None;
    for patch in &entry.source {
        let next = message_language(patch)?;
        if *language.get_or_insert(next) != next {
            return Err(invalid("A KH2 message patch cannot mix languages."));
        }
    }
    let language = language.filter(|_| entry.has_type("list")).ok_or_else(|| {
        invalid("A KH2 message patch requires a source and an archive entry type of List.")
    })?;
    Ok(NativeAction::MessagePatch {
        language,
        sources: names(&entry.source),
    })
}

fn message_language(patch: &Source) -> Result<NativeMessageLanguage, ImportError> {
    if !patch.is_file_with(&[SourceOption::Language]) {
        return Err(invalid(
            "A KH2 message patch source must be one plain YAML file with a language.",
        ));
    }
    let language = patch
        .language
        .as_deref()
        .ok_or_else(|| invalid("A KH2 message patch source must declare its language."))?;
    NativeMessageLanguage::parse(language).ok_or_else(|| {
        ImportError::UnsupportedMethod(format!("kh2msg/language/{}", language.to_ascii_lowercase()))
    })
}

pub(super) fn spawn_point(entry: &Source) -> Result<NativeAction, ImportError> {
    let patch = match entry.source.as_slice() {
        [patch] if entry.has_type("areadataspawn") => patch,
        _ => {
            return Err(invalid(
                "A spawnpoint recipe requires one source and an archive entry type of AreaDataSpawn.",
            ));
        }
    };
    if !patch.is_file_with(&[]) {
        return Err(invalid("A spawnpoint source must be one plain YAML file."));
    }
    Ok(NativeAction::SpawnPoint {
        source: patch.name.clone(),
    })
}

pub(super) fn area_script(entry: &Source) -> Result<NativeAction, ImportError> {
    if !entry.has_type("areadatascript") || entry.source.is_empty() {
        return Err(invalid(
            "An area-data script recipe requires at least one source and an archive entry type of AreaDataScript.",
        ));
    }
    if !entry.source.iter().all(|script| script.is_file_with(&[])) {
        return Err(invalid(
            "An area-data script source must be one plain declarative file.",
        ));
    }
    Ok(NativeAction::AreaDataScript {
        sources: names(&entry.source),
    })
}

/// A synthesis table inside `mixdata.bar`.
pub(super) fn synthesis(entry: &Source) -> Result<NativeAction, ImportError> {
    if !entry.has_type("synthesis") || entry.source.is_empty() {
        return Err(invalid(
            "A synthesis patch requires at least one source and an archive entry type of Synthesis.",
        ));
    }
    let kind = NativeSynthesisPatchKind::from_entry_name(&entry.name).ok_or_else(|| {
        invalid("A synthesis patch must target reci, cond, or leve in mixdata.bar.")
    })?;
    for patch in &entry.source {
        if synthesis_kind(patch)? != kind {
            return Err(invalid(
                "A synthesis patch source type does not match its target entry.",
            ));
        }
    }
    Ok(NativeAction::SynthesisPatch {
        kind,
        sources: names(&entry.source),
    })
}

/// A synthesis table that is a file of its own.
pub(super) fn root_synthesis(sources: &[Source]) -> Result<NativeAction, ImportError> {
    let mut table = None;
    for patch in sources {
        let kind = synthesis_kind(patch)?;
        if *table.get_or_insert(kind) != kind {
            return Err(invalid("A root synthesis patch cannot mix table types."));
        }
    }
    let kind = table.ok_or_else(|| {
        invalid("A root synthesis patch requires at least one declarative source.")
    })?;
    Ok(NativeAction::SynthesisPatch {
        kind,
        sources: names(sources),
    })
}

fn synthesis_kind(patch: &Source) -> Result<NativeSynthesisPatchKind, ImportError> {
    if !patch.is_file_with(&[SourceOption::Type]) {
        return Err(invalid(
            "A synthesis patch source must be one plain YAML file with a table type.",
        ));
    }
    patch
        .kind
        .as_deref()
        .and_then(NativeSynthesisPatchKind::parse)
        .ok_or_else(|| {
            invalid("A synthesis patch source type must be recipe, condition, or level.")
        })
}

fn names(sources: &[Source]) -> Vec<String> {
    sources.iter().map(|source| source.name.clone()).collect()
}
