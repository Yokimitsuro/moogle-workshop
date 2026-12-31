//! Writes the `.khmod` file.

use moogle_adapter_unreal_pak::TARGET_PREFIX;
use moogle_mod_package::{MANIFEST_NAME, ModPackage, PackageLimits};
use moogle_repository_import::port_install_path;
use serde::Serialize;
use std::io::Write;
use std::path::Path;
use tempfile::NamedTempFile;
use zip::ZipWriter;
use zip::write::SimpleFileOptions;

use crate::Progress;
use crate::contents::{Contents, Copier};
use crate::details::{About, ModDetails, version};
use crate::error::{Error, Result};
use crate::game::{GameFiles, Kind};
use crate::options::OPTIONS;
use crate::place::Placed;
use crate::review::FolderReview;

#[derive(Serialize)]
struct Manifest {
    format_version: u32,
    id: String,
    name: String,
    version: String,
    authors: [String; 1],
    #[serde(skip_serializing_if = "Option::is_none")]
    description: Option<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    dependencies: Vec<Dependency>,
    variants: [Variant; 1],
}

#[derive(Serialize)]
struct Dependency {
    id: String,
    requirement: &'static str,
    url: String,
}

#[derive(Serialize)]
struct Variant {
    id: &'static str,
    games: [&'static str; 1],
    editions: [&'static str; 1],
    operations: Vec<Operation>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    optional_groups: Vec<OptionalGroup>,
}

#[derive(Serialize)]
struct OptionalGroup {
    id: String,
    name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    only_one_of: Option<String>,
    operations: Vec<Operation>,
}

#[derive(Serialize)]
struct Operation {
    kind: &'static str,
    target: Target,
    source: String,
    size: u64,
    sha256: String,
}

#[derive(Serialize)]
struct Target {
    path: String,
}

/// Makes a mod with the files that the folder has now, and saves it in `output`.
///
/// The file appears in its place only when it is complete, and it replaces the one that was there.
pub fn create(
    root: &Path,
    game: &str,
    installed: Option<&dyn GameFiles>,
    details: &ModDetails,
    output: &Path,
    progress: Progress<'_>,
) -> Result<FolderReview> {
    let version = version(&details.version).ok_or(Error::Version)?;
    let contents = Contents::read(root, game, installed, details, progress)?;
    let folder = output.parent().ok_or(Error::NoFolder)?;
    let mut archive = ZipWriter::new(NamedTempFile::new_in(folder)?);
    let (operations, optional_groups) = add_files(&mut archive, &contents, progress)?;
    if let Some(picture) = &contents.picture {
        let name = format!("media/icon.{}", picture.extension());
        archive.start_file(name, SimpleFileOptions::default())?;
        archive.write_all(&picture.bytes)?;
    }
    let about = &contents.about;
    let manifest = toml::to_string(&Manifest {
        format_version: format_version(about, &optional_groups),
        id: about.id.clone(),
        name: about.name.clone(),
        version: version.to_string(),
        authors: [about.author.clone()],
        description: about.description.clone(),
        dependencies: about
            .needs
            .iter()
            .map(|needed| Dependency {
                id: needed.id.clone(),
                requirement: "*",
                url: needed.url.clone(),
            })
            .collect(),
        variants: [Variant {
            id: "files",
            games: [contents.game.id],
            editions: [contents.game.edition],
            operations,
            optional_groups,
        }],
    })?;
    archive.start_file(MANIFEST_NAME, SimpleFileOptions::default())?;
    archive.write_all(manifest.as_bytes())?;
    let temporary = archive.finish()?;
    temporary.as_file().sync_all()?;
    // Nobody should receive a file that the application cannot open.
    ModPackage::open(temporary.path(), &PackageLimits::default())?;
    temporary
        .persist(output)
        .map_err(|error| Error::Io(error.error))?;
    Ok(contents.review())
}

/// The oldest one that has everything this mod needs.
fn format_version(about: &About, options: &[OptionalGroup]) -> u32 {
    let has_groups = options.iter().any(|option| option.only_one_of.is_some());
    if has_groups || !about.needs.is_empty() {
        6
    } else if options.is_empty() {
        1
    } else {
        // An option can replace a file of the mod.
        5
    }
}

fn add_files(
    archive: &mut ZipWriter<NamedTempFile>,
    contents: &Contents<'_>,
    progress: Progress<'_>,
) -> Result<(Vec<Operation>, Vec<OptionalGroup>)> {
    let mut copier = contents.copier(progress);
    let always = add_part(archive, contents, &contents.found.always, "", &mut copier)?;
    let mut groups = Vec::new();
    for option in contents.found.used_options() {
        let folder = format!("{OPTIONS}/{}/", option.id);
        groups.push(OptionalGroup {
            id: option.id.clone(),
            name: option.name.clone(),
            only_one_of: contents.group_of(option).map(str::to_owned),
            operations: add_part(archive, contents, &option.placed, &folder, &mut copier)?,
        });
    }
    Ok((always, groups))
}

/// Adds the files inside `folder`, which ends with a slash or is empty.
fn add_part(
    archive: &mut ZipWriter<NamedTempFile>,
    contents: &Contents<'_>,
    placed: &Placed,
    folder: &str,
    copier: &mut Copier<'_>,
) -> Result<Vec<Operation>> {
    let Contents { game, about, .. } = contents;
    let options = contents.zip_options();
    let mut operations = Vec::with_capacity(placed.files.len());
    for file in contents.files_of(placed) {
        let name = file.name();
        let source = format!("content/{folder}{name}");
        archive.start_file(&source, options)?;
        let (size, sha256) = copier.copy(&file, archive)?;
        let (kind, path) = match game.kind {
            Kind::Collection => ("replace", name.to_owned()),
            Kind::Port => {
                let path = port_install_path(game.id, &about.name, &about.id, name)?;
                ("replace", path)
            }
            Kind::Unreal => ("add", format!("{TARGET_PREFIX}{sha256}.pak")),
        };
        operations.push(Operation {
            kind,
            target: Target { path },
            source,
            size,
            sha256,
        });
    }
    Ok(operations)
}
