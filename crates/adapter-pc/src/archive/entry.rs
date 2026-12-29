//! New content for one entry of a BAR archive.

use moogle_adapter_api::Observer;
use moogle_domain::{ArchiveEntryAction, ContentRef, MessageLanguage, MessagePatchKind};
use moogle_formats_bar::{BarError, Selector as BarSelector};
use moogle_formats_kh2_areascript::{MAX_AREA_SCRIPT_BYTES, patch_area_script};
use moogle_formats_kh2_message as message;
use moogle_formats_kh2_spawnpoint::compile_spawnpoint;
use std::path::Path;

use crate::content::read_verified_content;
use crate::error::{Error, Result};
use crate::progress::stop_check;

use super::files::read_archive_entry;
use super::lists::patch_archive_list_entry;
use super::rebuild::{ArchiveBuildContext, rebuild_nested_archive_entry};

pub(super) fn materialize_archive_entry(
    context: &ArchiveBuildContext<'_>,
    input: &Path,
    selector: BarSelector,
    action: &ArchiveEntryAction,
    sequence: &mut u64,
    observer: &mut Observer<'_>,
) -> Result<Vec<u8>> {
    match action {
        ArchiveEntryAction::Replace(source) => {
            read_verified_content(context.content, source, "recipe payload size", observer)
        }
        ArchiveEntryAction::CopyOriginal(source) => context
            .installation
            .ok_or_else(|| Error::Unsupported("original source overlay".into()))?
            .read_original_asset(source, observer),
        ArchiveEntryAction::ListPatch { kind, patches } => {
            patch_archive_list_entry(input, selector, kind, patches, context.content, observer)
        }
        ArchiveEntryAction::MessagePatch { kind, patches } => {
            patch_messages(context, input, selector, kind, patches, observer)
        }
        ArchiveEntryAction::SpawnPoint { source } => {
            compile_spawnpoint_source(context, source, observer)
        }
        ArchiveEntryAction::AreaDataScript { sources } => {
            patch_area_data_script(context, input, selector, sources, observer)
        }
        ArchiveEntryAction::Transform(recipe) => {
            rebuild_nested_archive_entry(context, input, selector, recipe, sequence, observer)
        }
    }
}

fn patch_messages(
    context: &ArchiveBuildContext<'_>,
    input: &Path,
    selector: BarSelector,
    kind: &MessagePatchKind,
    patches: &[ContentRef],
    observer: &mut Observer<'_>,
) -> Result<Vec<u8>> {
    let mut bytes = read_archive_entry(
        input,
        selector,
        message::MAX_MESSAGE_FILE_BYTES,
        "reading-message-list",
        observer,
    )?;
    let MessagePatchKind::Kh2System { language } = kind;
    let language = message_language(language);
    for (index, patch) in patches.iter().enumerate() {
        let yaml = read_verified_content(
            context.content,
            patch,
            "message patch payload size",
            observer,
        )?;
        let stop = stop_check(
            observer,
            "patching-message-list",
            index as u64,
            patches.len() as u64,
        );
        bytes =
            message::patch_system_messages(&bytes, &yaml, language, &stop).map_err(|source| {
                Error::MessagePatchAt {
                    path: patch.path.as_str().to_owned(),
                    source,
                }
            })?;
    }
    Ok(bytes)
}

fn message_language(language: &MessageLanguage) -> message::MessageLanguage {
    match language {
        MessageLanguage::English => message::MessageLanguage::English,
        MessageLanguage::French => message::MessageLanguage::French,
        MessageLanguage::German => message::MessageLanguage::German,
        MessageLanguage::Italian => message::MessageLanguage::Italian,
        MessageLanguage::Spanish => message::MessageLanguage::Spanish,
        MessageLanguage::Japanese => message::MessageLanguage::Japanese,
    }
}

fn compile_spawnpoint_source(
    context: &ArchiveBuildContext<'_>,
    source: &ContentRef,
    observer: &mut Observer<'_>,
) -> Result<Vec<u8>> {
    let yaml = read_verified_content(context.content, source, "spawnpoint source size", observer)?;
    let stop = stop_check(observer, "compiling-spawnpoint", 0, 1);
    compile_spawnpoint(&yaml, &stop).map_err(|error| Error::SpawnPointAt {
        path: source.path.as_str().to_owned(),
        source: error,
    })
}

fn patch_area_data_script(
    context: &ArchiveBuildContext<'_>,
    input: &Path,
    selector: BarSelector,
    sources: &[ContentRef],
    observer: &mut Observer<'_>,
) -> Result<Vec<u8>> {
    let original = match read_archive_entry(
        input,
        selector,
        MAX_AREA_SCRIPT_BYTES,
        "reading-area-script",
        observer,
    ) {
        // The map does not have this script yet.
        Err(Error::Archive(BarError::Selector)) => Vec::new(),
        original => original?,
    };
    let mut scripts = Vec::with_capacity(sources.len());
    for source in sources {
        scripts.push(read_verified_content(
            context.content,
            source,
            "area-script source size",
            observer,
        )?);
    }
    let scripts = scripts.iter().map(Vec::as_slice).collect::<Vec<_>>();
    let stop = stop_check(observer, "patching-area-script", 0, sources.len() as u64);
    Ok(patch_area_script(&original, &scripts, &stop)?)
}
