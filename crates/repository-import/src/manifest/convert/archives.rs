//! Changes to the entries of an archive, which can have other archives inside.

use super::merge::merge_entries;
use super::{files, images, invalid, patches};
use crate::error::ImportError;
use crate::manifest::actions::{ArchiveTree, ArchiveTreeEntry, NativeAction, NativeSelector};
use crate::manifest::motionset::LegacyMotionsetType;
use crate::manifest::schema::Source;

/// The entries of a BAR archive.
pub(super) fn bar(
    sources: &[Source],
    motionset_type: Option<LegacyMotionsetType>,
) -> Result<ArchiveTree, ImportError> {
    if sources.is_empty() {
        return Err(invalid("An archive recipe is empty."));
    }
    Ok(ArchiveTree {
        motionset_type,
        entries: entries(sources, bar_entry)?,
    })
}

/// The entries of an ARC archive of Birth by Sleep.
pub(super) fn bbs_arc(sources: &[Source]) -> Result<ArchiveTree, ImportError> {
    if sources.is_empty() {
        return Err(invalid("A BBS ARC recipe is empty."));
    }
    Ok(ArchiveTree {
        motionset_type: None,
        entries: entries(sources, bbs_arc_entry)?,
    })
}

fn entries(
    sources: &[Source],
    entry: impl Fn(&Source) -> Result<ArchiveTreeEntry, ImportError>,
) -> Result<Vec<ArchiveTreeEntry>, ImportError> {
    let entries = sources.iter().map(entry).collect::<Result<Vec<_>, _>>()?;
    merge_entries(entries).ok_or_else(|| {
        invalid("An archive recipe changes the same entry in ways that cannot be joined.")
    })
}

fn bar_entry(source: &Source) -> Result<ArchiveTreeEntry, ImportError> {
    let selector = bar_selector(source)?;
    if !source.extra.is_empty() || source.is_swizzled {
        return Err(invalid("Archive entries cannot contain unknown options."));
    }
    let sources = source.source.as_slice();
    let method = source
        .method
        .as_deref()
        .ok_or_else(|| invalid("An archive entry requires a method."))?;
    let action = match method {
        "copy" => match sources {
            [file] => files::copy(file)?,
            _ => {
                return Err(invalid(
                    "An archive copy entry requires exactly one source file.",
                ));
            }
        },
        "bar" | "binarc" => NativeAction::Archive(bar(sources, source.motionset_type)?),
        "listpatch" => patches::list(source)?,
        "kh2msg" => patches::message(source)?,
        "spawnpoint" => patches::spawn_point(source)?,
        "areadatascript" => patches::area_script(source)?,
        "synthpatch" => patches::synthesis(source)?,
        "bdscript" if source.has_type("bdx") => files::script(sources)?,
        "bdscript" => {
            return Err(invalid(
                "A BDX archive entry requires exactly one bdscript source and an entry type of Bdx.",
            ));
        }
        "fac" => images::fac(sources)?,
        "imd" | "imgd" => images::imgd(sources)?,
        "imz" | "imgz" => images::imgz(sources)?,
        method => return Err(ImportError::UnsupportedMethod(method.to_owned())),
    };
    Ok(ArchiveTreeEntry { selector, action })
}

fn bbs_arc_entry(source: &Source) -> Result<ArchiveTreeEntry, ImportError> {
    if source.index.is_some()
        || !moogle_formats_bbs_arc::valid_name(&source.name)
        || source.kind.is_some()
        || source.language.is_some()
        || !source.extra.is_empty()
        || source.is_swizzled
    {
        return Err(invalid(
            "A BBS ARC selector requires a plain printable ASCII file name of at most 16 bytes.",
        ));
    }
    let method = source
        .method
        .as_deref()
        .ok_or_else(|| invalid("A BBS ARC entry requires a method."))?;
    let action = match (method, source.source.as_slice()) {
        ("copy", [file]) => files::copy(file)?,
        ("copy", _) => {
            return Err(invalid(
                "A BBS ARC copy entry requires exactly one source file.",
            ));
        }
        ("bbsarc", sources) => NativeAction::BbsArc(bbs_arc(sources)?),
        (method, _) => {
            return Err(ImportError::UnsupportedMethod(format!("bbsarc/{method}")));
        }
    };
    Ok(ArchiveTreeEntry {
        selector: NativeSelector::Name(source.name.clone()),
        action,
    })
}

fn bar_selector(source: &Source) -> Result<NativeSelector, ImportError> {
    if let Some(position) = source.index {
        if !source.name.is_empty() {
            return Err(invalid(
                "An indexed archive selector cannot also declare a name.",
            ));
        }
        return Ok(NativeSelector::Position(position));
    }
    // Existing mods leave out both fields to mean the first entry.
    if source.name.is_empty() {
        return Ok(NativeSelector::Position(0));
    }
    if !source.name.bytes().all(|byte| byte.is_ascii_graphic()) || source.name.contains('/') {
        return Err(invalid(
            "A named archive selector requires printable ASCII characters.",
        ));
    }
    let kind = source
        .kind
        .as_deref()
        .and_then(bar_entry_type)
        .ok_or_else(|| {
            invalid("This symbolic archive entry type does not have a verified numeric mapping.")
        })?;
    Ok(NativeSelector::Named {
        kind,
        // The archive only has room for four letters, and mods write longer names.
        name: source.name.chars().take(4).collect(),
    })
}

/// The number that a BAR archive stores for each type of entry.
fn bar_entry_type(name: &str) -> Option<u16> {
    Some(match name.to_ascii_lowercase().as_str() {
        "dummy" => 0,
        "binary" => 1,
        "list" => 2,
        "bdx" => 3,
        "model" => 4,
        "drawoctaltree" => 5,
        "collisionoctaltree" => 6,
        "modeltexture" => 7,
        "dpx" => 8,
        "motion" => 9,
        "tim2" => 10,
        "cameraoctaltree" => 11,
        "areadataspawn" => 12,
        "areadatascript" => 13,
        "fogcolor" => 14,
        "coloroctaltree" => 15,
        "motiontriggers" => 16,
        "anb" => 17,
        "pax" => 18,
        "mapcollision2" => 19,
        "motionset" => 20,
        "bgobjplacement" => 21,
        "event" => 22,
        "modelcollision" => 23,
        "imgd" => 24,
        "seqd" => 25,
        "layout" => 28,
        "imgz" => 29,
        "animationmap" => 30,
        "seb" => 31,
        "wd" => 32,
        "unknown33" => 33,
        "iopvoice" => 34,
        "rawbitmap" => 36,
        "memorycard" => 37,
        "wrappedcollisiondata" => 38,
        "unknown39" => 39,
        "unknown40" => 40,
        "unknown41" => 41,
        "minigame" => 42,
        "jimidata" => 43,
        "progress" => 44,
        "synthesis" => 45,
        "barunknown" => 46,
        "vibration" => 47,
        "vag" => 48,
        _ => return None,
    })
}
