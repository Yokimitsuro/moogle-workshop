//! The mods that are too large for a repository of GitHub. Their files go in the ZIP files of a
//! release, and the repository only has the `mod.yml` and the icon.

use moogle_repository_import::{NewDownload, NewOption, NewRecipe, write_recipe};
use std::collections::BTreeSet;
use std::fs::{self, File};
use std::path::Path;
use zip::ZipWriter;

use crate::Progress;
use crate::contents::{Contents, Copier, PackedFile};
use crate::details::readable;
use crate::error::{Error, Result};
use crate::game::Kind;
use crate::mod_folder::{about, names, write_icon};
use crate::options::{OPTIONS, unique};
use crate::review::PlacedOption;

/// The page of GitHub does not take larger files for a repository.
const MAX_FILE: u64 = 25_000_000;
/// GitHub asks for smaller repositories than this.
const MAX_REPOSITORY: u64 = 1_000_000_000;
/// A release accepts a little more than this in each file.
const MAX_ZIP: u64 = 2_000_000_000;

/// The files that are always used, or the ones of an option.
struct Part<'a> {
    option: Option<&'a PlacedOption>,
    files: Vec<PackedFile<'a>>,
}

impl Part<'_> {
    /// The folder of its files in the ZIP, with a slash at the end.
    fn folder(&self, contents: &Contents<'_>) -> String {
        match self.option {
            // The `mod.yml` names each file, and two options can have the same one.
            Some(option) if contents.game.kind == Kind::Collection => {
                format!("{OPTIONS}/{}/", option.name)
            }
            _ => String::new(),
        }
    }
}

fn parts<'a>(contents: &'a Contents<'_>) -> Vec<Part<'a>> {
    let options = contents.found.used_options().map(|option| Part {
        option: Some(option),
        files: contents.files_of(&option.placed),
    });
    let always = Part {
        option: None,
        files: contents.files_of(&contents.found.always),
    };
    std::iter::once(always).chain(options).collect()
}

pub(crate) fn is_needed(contents: &Contents<'_>) -> bool {
    let parts = parts(contents);
    let sizes = parts.iter().flat_map(|part| &part.files);
    let sizes: Vec<_> = sizes.map(PackedFile::size).collect();
    sizes.iter().any(|size| *size > MAX_FILE) || sizes.iter().sum::<u64>() > MAX_REPOSITORY
}

pub(crate) fn write(folder: &Path, contents: &Contents<'_>, progress: Progress<'_>) -> Result<()> {
    write_with(folder, contents, MAX_ZIP, progress)
}

fn write_with(
    folder: &Path,
    contents: &Contents<'_>,
    max_zip: u64,
    progress: Progress<'_>,
) -> Result<()> {
    let repository = folder.join("repository");
    let release = folder.join("release");
    fs::create_dir(&repository)?;
    fs::create_dir(&release)?;
    let base = match readable(&contents.about.name) {
        name if name.is_empty() => "mod".to_owned(),
        name => name,
    };
    let parts = parts(contents);
    let mut copier = contents.copier(progress);
    let mut used = BTreeSet::new();
    let mut downloads = Vec::new();
    for part in &parts {
        let zips = split(&part.files, max_zip)?;
        for (number, files) in (1..).zip(&zips) {
            let option = part.option.map(|option| format!("-{}", option.id));
            let number = (zips.len() > 1).then(|| format!("-{number}"));
            // GitHub changes the names with other letters.
            let name = [Some(base.clone()), option, number];
            let name: String = name.into_iter().flatten().collect();
            let file = format!("{}.zip", unique(&name, &mut used));
            let folder = part.folder(contents);
            write_zip(&release.join(&file), files, &folder, contents, &mut copier)?;
            downloads.push(NewDownload {
                file,
                option: part.option.map(|option| option.name.as_str()),
                group: part.option.and_then(|option| contents.group_of(option)),
            });
        }
    }
    let logo = write_icon(&repository, contents.picture.as_ref())?;
    let mut recipe = NewRecipe {
        downloads,
        ..about(&contents.about, contents.game.id, logo.as_deref())
    };
    // In the other games, the files already say where they go.
    if contents.game.kind == Kind::Collection {
        for part in &parts {
            let files = names(&part.files);
            match part.option {
                None => recipe.files = files,
                Some(option) => recipe.options.push(NewOption {
                    key: &option.id,
                    title: &option.name,
                    group: None,
                    folder: format!("{OPTIONS}/{}", option.name),
                    files,
                }),
            }
        }
    }
    Ok(write_recipe(&repository, &recipe)?)
}

/// Shares the files out in as few ZIP files as possible, in their order.
fn split<'a, 'b>(files: &'b [PackedFile<'a>], max: u64) -> Result<Vec<Vec<&'b PackedFile<'a>>>> {
    let mut zips = Vec::<(u64, Vec<_>)>::new();
    for file in files {
        let size = file.size();
        if size > max {
            return Err(Error::TooLargeForRelease(file.name().to_owned()));
        }
        match zips.last_mut() {
            Some((total, files)) if *total + size <= max => {
                *total += size;
                files.push(file);
            }
            _ => zips.push((size, vec![file])),
        }
    }
    Ok(zips.into_iter().map(|(_, files)| files).collect())
}

fn write_zip(
    path: &Path,
    files: &[&PackedFile<'_>],
    folder: &str,
    contents: &Contents<'_>,
    copier: &mut Copier<'_>,
) -> Result<()> {
    let mut archive = ZipWriter::new(File::create_new(path)?);
    for file in files {
        archive.start_file(format!("{folder}{}", file.name()), contents.zip_options())?;
        copier.copy(file, &mut archive)?;
    }
    archive.finish()?.sync_all()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use moogle_product_catalog::DAYS_PORT;
    use std::collections::BTreeMap;
    use tempfile::TempDir;
    use zip::ZipArchive;

    use super::*;
    use crate::details::ModDetails;

    const LARGE: u64 = 10;

    /// Files of five bytes.
    fn folder(files: &[&str]) -> TempDir {
        let folder = tempfile::tempdir().unwrap();
        for (number, file) in (10..).zip(files) {
            let path = folder.path().join(file);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, format!("abc{number}")).unwrap();
        }
        folder
    }

    fn details() -> ModDetails {
        let group = |option: &str| (option.to_owned(), "Color".to_owned());
        ModDetails {
            name: "Días HD".into(),
            author: "Ana".into(),
            version: "1".into(),
            description: String::new(),
            icon: None,
            groups: BTreeMap::from([group("Azul"), group("Rojo")]),
            needs: Vec::new(),
        }
    }

    /// The `mod.yml`, and each ZIP with its files.
    fn written(folder: &TempDir, game: &str) -> (String, Vec<(String, Vec<String>)>) {
        let details = details();
        let go_on: Progress<'_> = &|_, _, _| true;
        let contents = Contents::read(folder.path(), game, None, &details, go_on).unwrap();
        assert!(!is_needed(&contents));
        let place = tempfile::tempdir().unwrap();
        write_with(place.path(), &contents, LARGE, go_on).unwrap();
        let mut zips = Vec::new();
        for entry in fs::read_dir(place.path().join("release")).unwrap() {
            let path = entry.unwrap().path();
            let archive = ZipArchive::new(File::open(&path).unwrap()).unwrap();
            let files = archive.file_names().map(str::to_owned).collect();
            zips.push((
                path.file_name().unwrap().to_str().unwrap().to_owned(),
                files,
            ));
        }
        zips.sort();
        let recipe = fs::read_to_string(place.path().join("repository/mod.yml")).unwrap();
        (recipe, zips)
    }

    fn zip(name: &str, files: &[&str]) -> (String, Vec<String>) {
        let files = files.iter().map(ToString::to_string).collect();
        (name.to_owned(), files)
    }

    #[test]
    fn the_files_go_in_a_release_and_the_recipe_names_them() {
        let folder = folder(&[
            "mod.ini",
            "fonts/a.bin",
            "fonts/b.bin",
            "options/Azul/fonts/a.bin",
            "options/Rojo/fonts/a.bin",
            "options/Voces/Sead/v.bin",
        ]);
        let (recipe, zips) = written(&folder, DAYS_PORT);
        let expected = "\
title: Días HD
originalAuthor: Ana
game: khdays
download:
- file: d-as-hd-1.zip
- file: d-as-hd-2.zip
- file: d-as-hd-azul.zip
  option: Azul
  group: Color
- file: d-as-hd-rojo.zip
  option: Rojo
  group: Color
- file: d-as-hd-voces.zip
  option: Voces
";
        assert_eq!(recipe, expected);
        let expected = [
            zip("d-as-hd-1.zip", &["fonts/a.bin", "fonts/b.bin"]),
            zip("d-as-hd-2.zip", &["mod.ini"]),
            zip("d-as-hd-azul.zip", &["fonts/a.bin"]),
            zip("d-as-hd-rojo.zip", &["fonts/a.bin"]),
            zip("d-as-hd-voces.zip", &["Sead/v.bin"]),
        ];
        assert_eq!(zips, expected);
    }

    #[test]
    fn the_games_that_need_changes_have_them() {
        let folder = folder(&["obj/a.bin", "options/Azul/obj/a.bin", "options/1/obj/b.bin"]);
        let (recipe, zips) = written(&folder, "kh2-final-mix");
        let expected = "\
download:
- file: d-as-hd.zip
- file: d-as-hd-1.zip
  option: '1'
- file: d-as-hd-azul.zip
  option: Azul
  group: Color
assets:
- name: obj/a.bin
  method: copy
  source:
  - name: obj/a.bin
- name: obj/b.bin
  method: copy
  source:
  - name: options/1/obj/b.bin
- name: obj/a.bin
  method: copy
  source:
  - name: options/Azul/obj/a.bin
";
        assert!(recipe.ends_with(expected), "{recipe}");
        let expected = [
            zip("d-as-hd-1.zip", &["options/1/obj/b.bin"]),
            zip("d-as-hd-azul.zip", &["options/Azul/obj/a.bin"]),
            zip("d-as-hd.zip", &["obj/a.bin"]),
        ];
        assert_eq!(zips, expected);
    }

    #[test]
    fn only_the_large_mods_need_a_release() {
        let folder = folder(&["obj/a.bin"]);
        let is_needed_with = |size| {
            let file = File::options()
                .write(true)
                .open(folder.path().join("obj/a.bin"));
            file.unwrap().set_len(size).unwrap();
            let details = details();
            let contents = Contents::read(
                folder.path(),
                "kh2-final-mix",
                None,
                &details,
                &|_, _, _| true,
            );
            is_needed(&contents.unwrap())
        };
        assert!(!is_needed_with(MAX_FILE));
        assert!(is_needed_with(MAX_FILE + 1));
    }

    #[test]
    fn a_file_that_does_not_fit_is_named() {
        let folder = folder(&["obj/a.bin"]);
        let details = details();
        let go_on: Progress<'_> = &|_, _, _| true;
        let contents =
            Contents::read(folder.path(), "kh2-final-mix", None, &details, go_on).unwrap();
        let place = tempfile::tempdir().unwrap();
        let result = write_with(place.path(), &contents, 4, go_on);
        assert!(matches!(result, Err(Error::TooLargeForRelease(name)) if name == "obj/a.bin"));
    }
}
