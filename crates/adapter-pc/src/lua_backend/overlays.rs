//! Loose files that Panacea serves instead of the ones in the packages.

use moogle_adapter_api::{BuildEvent, ContentProvider, Observer};
use moogle_domain::{ArchiveRecipe, AssetTarget, ContentRef, Digest, ListPatchKind};
use moogle_formats_bar::create_to_new_file as create_bar_to_new_file;
use moogle_formats_pc_package::MAX_PAYLOAD;
use sha2::{Digest as _, Sha256};
use std::fs::File;
use std::io::Write;
use std::path::{Path, PathBuf};

use super::configuration::runtime_game;
use super::files::PANACEA_MOD_DIR;
use super::inputs::BackendInputs;
use crate::adapter::OriginalAssetProvider;
use crate::archive::rebuild::ArchiveBuildContext;
use crate::archive::{
    apply_root_list_patches, archive_recipe_can_create, bar_motionset, rebuild_archive_recipe_file,
};
use crate::content::copy_verified_content;
use crate::error::{Error, Result};
use crate::io;
use crate::progress::stop_check;

pub(super) const MAX_OVERLAYS: usize = 50_000;
const MAX_OVERLAY_BYTES: u64 = MAX_PAYLOAD;
const MAX_TOTAL_OVERLAY_BYTES: u64 = 16 * 1024 * 1024 * 1024;

#[derive(Debug, Clone)]
pub struct Overlay {
    pub(crate) destination: String,
    pub(crate) content: OverlayContent,
}

impl Overlay {
    pub fn destination(&self) -> &str {
        &self.destination
    }

    /// Whether its bytes also depend on the game's own files.
    pub fn reads_original_files(&self) -> bool {
        matches!(
            self.content,
            OverlayContent::Original(_)
                | OverlayContent::OriginalListPatch { .. }
                | OverlayContent::OriginalArchive { .. }
        )
    }
}

#[derive(Debug, Clone)]
pub(crate) enum OverlayContent {
    Direct(ContentRef),
    Original(AssetTarget),
    OriginalListPatch {
        source: AssetTarget,
        kind: ListPatchKind,
        patches: Vec<ContentRef>,
    },
    Archive {
        base: Option<ContentRef>,
        recipe: ArchiveRecipe,
    },
    OriginalArchive {
        source: AssetTarget,
        recipe: ArchiveRecipe,
    },
}

pub(crate) fn overlay(game: &str, target: &str, content: ContentRef) -> Result<Overlay> {
    let game = runtime_game(game)?;
    if target.is_empty()
        || target.len() > 4_096
        || content.size == 0
        || content.size > MAX_OVERLAY_BYTES
    {
        return Err(Error::Unsupported(target.to_owned()));
    }
    Ok(Overlay {
        destination: format!("{PANACEA_MOD_DIR}/{game}/{target}"),
        content: OverlayContent::Direct(content),
    })
}

pub(crate) fn archive_overlay(
    game: &str,
    target: &str,
    base: Option<ContentRef>,
    recipe: ArchiveRecipe,
) -> Result<Overlay> {
    let game = runtime_game(game)?;
    if target.is_empty() || target.len() > 4_096 {
        return Err(Error::Unsupported(target.to_owned()));
    }
    Ok(Overlay {
        destination: format!("{PANACEA_MOD_DIR}/{game}/{target}"),
        content: OverlayContent::Archive { base, recipe },
    })
}

pub(crate) fn original_overlay(game: &str, target: &str, source: AssetTarget) -> Result<Overlay> {
    let game = runtime_game(game)?;
    if target.is_empty() || target.len() > 4_096 {
        return Err(Error::Unsupported(target.to_owned()));
    }
    Ok(Overlay {
        destination: format!("{PANACEA_MOD_DIR}/{game}/{target}"),
        content: OverlayContent::Original(source),
    })
}

pub(crate) fn original_list_patch_overlay(
    game: &str,
    target: &str,
    source: AssetTarget,
    kind: ListPatchKind,
    patches: Vec<ContentRef>,
) -> Result<Overlay> {
    let game = runtime_game(game)?;
    if target.is_empty() || target.len() > 4_096 || patches.is_empty() {
        return Err(Error::Unsupported(target.to_owned()));
    }
    Ok(Overlay {
        destination: format!("{PANACEA_MOD_DIR}/{game}/{target}"),
        content: OverlayContent::OriginalListPatch {
            source,
            kind,
            patches,
        },
    })
}

pub(crate) fn original_archive_overlay(
    game: &str,
    target: &str,
    source: AssetTarget,
    recipe: ArchiveRecipe,
) -> Result<Overlay> {
    let game = runtime_game(game)?;
    if target.is_empty() || target.len() > 4_096 {
        return Err(Error::Unsupported(target.to_owned()));
    }
    Ok(Overlay {
        destination: format!("{PANACEA_MOD_DIR}/{game}/{target}"),
        content: OverlayContent::OriginalArchive { source, recipe },
    })
}

pub(super) struct PreparedOverlay {
    pub(super) destination: String,
    pub(super) path: PathBuf,
    pub(super) size: u64,
    pub(super) digest: Digest,
}

pub(super) fn prepare_overlays(
    inputs: &BackendInputs<'_>,
    content: &dyn ContentProvider,
    workspace: &Path,
    observer: &mut Observer<'_>,
) -> Result<Vec<PreparedOverlay>> {
    check_overlay_sizes(inputs.overlays)?;
    let indexed = inputs.overlays.iter().enumerate().collect::<Vec<_>>();
    let prepared = in_parallel(
        &indexed,
        "preparing-panacea-overlays",
        observer,
        |(index, overlay), observer| {
            let path = workspace.join(format!("overlay-{index}.bin"));
            let (size, digest) = materialize_overlay(
                overlay,
                inputs.originals,
                content,
                &path,
                &workspace.join(format!("overlay-{index}")),
                observer,
            )?;
            Ok(PreparedOverlay {
                destination: overlay.destination.clone(),
                path,
                size,
                digest,
            })
        },
    )?;
    check_overlay_total(prepared.iter().map(|overlay| overlay.size))?;
    Ok(prepared)
}

/// Rejects declared sizes before anything is written.
pub(crate) fn check_overlay_sizes(overlays: &[Overlay]) -> Result<()> {
    check_overlay_total(
        overlays
            .iter()
            .filter_map(|overlay| match &overlay.content {
                OverlayContent::Direct(source) => Some(source.size),
                _ => None,
            }),
    )
}

pub(crate) fn check_overlay_total(sizes: impl Iterator<Item = u64>) -> Result<()> {
    let mut total = 0_u64;
    for size in sizes {
        total = total.saturating_add(size);
        if size == 0 || size > MAX_OVERLAY_BYTES || total > MAX_TOTAL_OVERLAY_BYTES {
            return Err(Error::Invalid("data overlay size limit"));
        }
    }
    Ok(())
}

/// Runs independent work on several threads. Every task receives an observer
/// that only answers whether it must stop; the caller's observer gets the count.
pub(crate) fn in_parallel<T: Sync, R: Send>(
    items: &[T],
    phase: &'static str,
    observer: &mut Observer<'_>,
    work: impl Fn(&T, &mut Observer<'_>) -> Result<R> + Sync,
) -> Result<Vec<R>> {
    let total = items.len() as u64;
    moogle_parallel::map(
        items,
        &mut |completed| {
            observer(BuildEvent {
                phase,
                completed: completed as u64,
                total,
            })
        },
        |item, stop| work(item, &mut |_| !stop.requested()),
    )
    .map_err(|failure| match failure {
        moogle_parallel::Failure::Task(error) => error,
        moogle_parallel::Failure::Cancelled => Error::Cancelled,
    })
}

/// Writes one overlay to `output`, a new file, and returns its size and digest.
/// Whoever uses the file checks it first. `workspace` is a new temporary folder.
pub(crate) fn materialize_overlay(
    overlay: &Overlay,
    originals: Option<&dyn OriginalAssetProvider>,
    content: &dyn ContentProvider,
    output: &Path,
    workspace: &Path,
    observer: &mut Observer<'_>,
) -> Result<(u64, Digest)> {
    let read_original = |source: &AssetTarget, observer: &mut Observer<'_>| {
        let originals =
            originals.ok_or_else(|| Error::Unsupported("original source overlay".into()))?;
        let size = originals.original_asset_size(source)?;
        if size == 0 || size > MAX_OVERLAY_BYTES {
            return Err(Error::Invalid("data overlay size limit"));
        }
        let bytes = originals.read_original_asset(source, observer)?;
        if bytes.len() as u64 != size {
            return Err(Error::Changed);
        }
        Ok((originals, bytes))
    };
    let bytes = match &overlay.content {
        OverlayContent::Direct(source) => {
            if source.size == 0 || source.size > MAX_OVERLAY_BYTES {
                return Err(Error::Invalid("data overlay size limit"));
            }
            copy_verified_content(content, source, &mut File::create_new(output)?, observer)?;
            return Ok((source.size, source.digest));
        }
        OverlayContent::Original(source) => read_original(source, observer)?.1,
        OverlayContent::OriginalListPatch {
            source,
            kind,
            patches,
        } => {
            let (_, bytes) = read_original(source, observer)?;
            apply_root_list_patches(kind, patches, bytes, content, observer).map_err(|error| {
                Error::Runtime(format!(
                    "could not prepare data overlay '{}': {error}",
                    overlay.destination
                ))
            })?
        }
        OverlayContent::Archive { base, recipe } => {
            if base.is_none() && !archive_recipe_can_create(recipe) {
                return Err(Error::Invalid("new BAR recipe needs an existing base"));
            }
            std::fs::create_dir(workspace)?;
            let input_path = workspace.join("input.bar");
            if let Some(source) = base {
                if source.size == 0 || source.size > MAX_OVERLAY_BYTES {
                    return Err(Error::Invalid("data overlay size limit"));
                }
                let mut input = File::create_new(&input_path)?;
                copy_verified_content(content, source, &mut input, observer)?;
            } else {
                let motionset =
                    bar_motionset(recipe.format).ok_or(Error::Invalid("new BAR recipe format"))?;
                let stop = stop_check(observer, "creating-overlay-archive", 0, 1);
                create_bar_to_new_file(&input_path, motionset, &[], &stop)?;
            }
            return finish_archive_overlay(
                None,
                &input_path,
                recipe,
                content,
                workspace,
                output,
                observer,
            );
        }
        OverlayContent::OriginalArchive { source, recipe } => {
            let (originals, bytes) = read_original(source, observer)?;
            std::fs::create_dir(workspace)?;
            let input_path = workspace.join("input.bin");
            std::fs::write(&input_path, &bytes)?;
            return finish_archive_overlay(
                Some(originals),
                &input_path,
                recipe,
                content,
                workspace,
                output,
                observer,
            );
        }
    };
    let size = bytes.len() as u64;
    if size == 0 || size > MAX_OVERLAY_BYTES {
        return Err(Error::Invalid("data overlay size limit"));
    }
    File::create_new(output)?.write_all(&bytes)?;
    Ok((size, Digest::new(Sha256::digest(&bytes).into())))
}

fn finish_archive_overlay(
    originals: Option<&dyn OriginalAssetProvider>,
    input: &Path,
    recipe: &ArchiveRecipe,
    content: &dyn ContentProvider,
    workspace: &Path,
    output: &Path,
    observer: &mut Observer<'_>,
) -> Result<(u64, Digest)> {
    let context = ArchiveBuildContext {
        installation: originals,
        content,
        temporary: workspace,
    };
    let built = rebuild_archive_recipe_file(&context, input, recipe, &mut 0, observer)?;
    let size = std::fs::metadata(&built)?.len();
    if size == 0 || size > MAX_OVERLAY_BYTES {
        return Err(Error::Invalid("data overlay size limit"));
    }
    let digest = io::hash(&built, observer)?;
    std::fs::rename(&built, output)?;
    std::fs::remove_dir_all(workspace)?;
    Ok((size, digest))
}
