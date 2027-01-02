//! Prepares the files of a profile.

use moogle_adapter_api::{ContentProvider, Observer, in_parallel};
use moogle_domain::Digest;
use sha2::{Digest as _, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use std::fs::File;
use std::io::Write as _;
use std::path::{Path, PathBuf};

use super::folders::rename_folder;
use super::manifest::{MARKER, Record, manifest, read_manifest, relative_path, sorted};
use super::{CONTENT, holds, plugin_file};
use crate::error::{Error, Result};
use crate::lua_backend::inputs::BackendInputs;
use crate::lua_backend::overlays::{
    Overlay, OverlayContent, check_overlay_sizes, check_overlay_total, materialize_overlay,
};
use crate::lua_backend::plugin_file::PluginFile;
use crate::lua_backend::sources::prepare_plugins;

/// The folder only gets its final name when it is complete.
pub(super) fn build(
    cache_root: &Path,
    destination: &Path,
    key: Digest,
    inputs: &BackendInputs<'_>,
    content: &dyn ContentProvider,
    observer: &mut Observer<'_>,
) -> Result<()> {
    check_overlay_sizes(inputs.overlays)?;
    let temporary = tempfile::Builder::new()
        .prefix("profile-")
        .tempdir_in(cache_root)?;
    let work = Work {
        folder: temporary.path().join(CONTENT),
        workspaces: temporary.path().join("work"),
        reusable: reusable_files(cache_root),
        inputs,
        content,
    };
    std::fs::create_dir(&work.folder)?;
    std::fs::create_dir(&work.workspaces)?;
    let plugins = prepare_plugins(inputs.plugins, content, observer)?;
    let overlays = inputs
        .overlays
        .iter()
        .enumerate()
        .map(|(index, overlay)| Ok((index, relative_path(&overlay.destination)?, overlay)))
        .collect::<Result<Vec<_>>>()?;
    let names = plugins
        .iter()
        .map(|(destination, _)| relative_path(destination))
        .chain(overlays.iter().map(|(_, relative, _)| Ok(relative.clone())))
        .collect::<Result<Vec<_>>>()?;
    create_folders(&work.folder, names)?;

    let mut records = in_parallel(
        &overlays,
        "caching-profile",
        observer,
        |(index, relative, overlay), observer| work.write(*index, relative, overlay, observer),
    )?;
    check_overlay_total(records.iter().map(|record| record.size))?;
    for (destination, bytes) in plugins {
        let record = Record {
            relative: relative_path(&destination)?,
            size: bytes.len() as u64,
            digest: Digest::new(Sha256::digest(&bytes).into()),
        };
        let path = work.folder.join(&record.relative);
        File::create_new(&path)?.write_all(&bytes)?;
        // An antivirus can delete a DLL that was just written.
        holds(&path, &record, observer)?;
        records.push(record);
    }
    std::fs::remove_dir_all(&work.workspaces)?;
    std::fs::write(
        temporary.path().join(MARKER),
        manifest(key, &sorted(records)?),
    )?;
    rename_folder(temporary.path(), destination)?;
    std::mem::forget(temporary);
    Ok(())
}

/// Also checks that no file would replace another one.
fn create_folders(folder: &Path, names: Vec<String>) -> Result<()> {
    let names = names.into_iter().map(|relative| Record {
        relative,
        size: 0,
        digest: Digest::new([0; 32]),
    });
    let mut created = BTreeSet::new();
    for record in sorted(names.collect())? {
        let path = folder.join(record.relative);
        let parent = path
            .parent()
            .ok_or(Error::Invalid("profile cache destination"))?;
        if created.insert(parent.to_owned()) {
            std::fs::create_dir_all(parent)?;
        }
    }
    Ok(())
}

struct Work<'a> {
    folder: PathBuf,
    workspaces: PathBuf,
    /// Files of other profiles, by their content.
    reusable: BTreeMap<(Digest, u64), PathBuf>,
    inputs: &'a BackendInputs<'a>,
    content: &'a dyn ContentProvider,
}

impl Work<'_> {
    /// Writes a loose file, or shares the same one of another profile.
    fn write(
        &self,
        index: usize,
        relative: &str,
        overlay: &Overlay,
        observer: &mut Observer<'_>,
    ) -> Result<Record> {
        let path = self.folder.join(relative);
        if let OverlayContent::Direct(source) = &overlay.content
            && let Some(identical) = self.reusable.get(&(source.digest, source.size))
        {
            let record = Record {
                relative: relative.to_owned(),
                size: source.size,
                digest: source.digest,
            };
            if link_identical(identical, &path, &record) {
                return Ok(record);
            }
        }
        let (size, digest) = materialize_overlay(
            overlay,
            self.inputs.originals,
            self.content,
            &path,
            &self.workspaces.join(index.to_string()),
            observer,
        )?;
        Ok(Record {
            relative: relative.to_owned(),
            size,
            digest,
        })
    }
}

/// The files of the other profiles. Each one is checked when it is used.
fn reusable_files(cache_root: &Path) -> BTreeMap<(Digest, u64), PathBuf> {
    let mut files = BTreeMap::new();
    for entry in std::fs::read_dir(cache_root)
        .into_iter()
        .flatten()
        .flatten()
    {
        let Some(key) = entry
            .file_name()
            .to_str()
            .and_then(|name| name.parse::<Digest>().ok())
        else {
            continue;
        };
        let content = entry.path().join(CONTENT);
        for record in read_manifest(&entry.path(), key).unwrap_or_default() {
            // Each profile has its own plugins, with the settings that the player chose.
            if matches!(
                plugin_file(&record.relative),
                Some(PluginFile::Code | PluginFile::Settings)
            ) {
                continue;
            }
            files
                .entry((record.digest, record.size))
                .or_insert_with(|| content.join(record.relative));
        }
    }
    files
}

/// Both profiles use the same bytes on the disk. Returns whether the file is the right one.
fn link_identical(source: &Path, output: &Path, record: &Record) -> bool {
    if std::fs::hard_link(source, output).is_err() {
        return false;
    }
    // A damaged file must not go to another profile.
    if holds(output, record, &mut |_| true).is_ok() {
        return true;
    }
    let _ = std::fs::remove_file(output);
    false
}
