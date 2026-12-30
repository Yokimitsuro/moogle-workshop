//! Writes a folder with the files of the mod and its `mod.yml`, as in a repository.

use moogle_repository_import::{NewOption, NewRecipe, write_recipe};
use std::fs::{self, File};
use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};
use std::thread::sleep;
use std::time::Duration;

use crate::Progress;
use crate::contents::{Contents, Copier, PackedFile};
use crate::details::ModDetails;
use crate::error::{Error, Result};
use crate::game::GameFiles;
use crate::options::OPTIONS;
use crate::review::FolderReview;

/// It must also be valid with letters that take several bytes.
pub(crate) const MAX_NAME: usize = 60;
const RENAME_ATTEMPTS: u32 = 40;
const RENAME_PAUSE: Duration = Duration::from_millis(50);

/// Makes a new folder inside `destination` with the files that `root` has now, and returns its
/// path. The version is not used, because a `mod.yml` does not have one.
///
/// The folder appears only when it is complete, and it never replaces another one.
pub fn create_folder(
    root: &Path,
    game: &str,
    installed: Option<&dyn GameFiles>,
    details: &ModDetails,
    destination: &Path,
    progress: Progress<'_>,
) -> Result<(FolderReview, PathBuf)> {
    let output = destination.join(folder_name(&details.name));
    if output.symlink_metadata().is_ok() {
        return Err(Error::FolderExists);
    }
    // The next time, its files would be taken for files of the mod.
    if is_inside(destination, root)? {
        return Err(Error::InsideFiles);
    }
    let contents = Contents::read(root, game, installed, details, progress)?;
    let temporary = tempfile::Builder::new()
        .prefix(".moogle-")
        .tempdir_in(destination)?;
    // The temporary folder is private, and this one is not.
    let folder = temporary.path().join("mod");
    fs::create_dir(&folder)?;
    write(&folder, &contents, progress)?;
    rename(&folder, &output)?;
    Ok((contents.review(), output))
}

fn write(folder: &Path, contents: &Contents<'_>, progress: Progress<'_>) -> Result<()> {
    let mut copier = contents.copier(progress);
    let files = contents.files_of(&contents.found.always);
    write_part(folder, &files, &mut copier)?;
    let mut options = Vec::new();
    for option in contents.found.used_options() {
        let inside = format!("{OPTIONS}/{}", option.name);
        let files = contents.files_of(&option.placed);
        write_part(&folder.join(&inside), &files, &mut copier)?;
        options.push((option, inside, files));
    }
    let mut logo = None;
    if let Some(picture) = &contents.picture {
        let name = format!("icon.{}", picture.extension());
        fs::write(folder.join(&name), &picture.bytes)?;
        logo = Some(name);
    }
    let recipe = NewRecipe {
        title: &contents.about.name,
        author: &contents.about.author,
        description: contents.about.description.as_deref(),
        game: contents.game.id,
        logo: logo.as_deref(),
        files: names(&files),
        options: options
            .iter()
            .map(|(option, folder, files)| NewOption {
                key: &option.id,
                title: &option.name,
                folder: folder.clone(),
                files: names(files),
            })
            .collect(),
    };
    Ok(write_recipe(folder, &recipe)?)
}

fn write_part(folder: &Path, files: &[PackedFile<'_>], copier: &mut Copier<'_>) -> Result<()> {
    for file in files {
        let path = folder.join(file.name());
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        copier.copy(file, &mut File::create_new(path)?)?;
    }
    Ok(())
}

fn names<'a>(files: &'a [PackedFile<'_>]) -> Vec<&'a str> {
    files.iter().map(PackedFile::name).collect()
}

/// The name of the mod, without the letters that Windows does not accept.
pub(crate) fn folder_name(name: &str) -> String {
    let is_allowed = |letter: &char| !letter.is_control() && !r#"<>:"/\|?*"#.contains(*letter);
    let letters = name.chars().map(|letter| match letter {
        letter if is_allowed(&letter) => letter,
        _ => '-',
    });
    let name: String = letters.take(MAX_NAME).collect();
    match name.trim_matches(['.', ' ']) {
        "" => "Mod".to_owned(),
        name => name.to_owned(),
    }
}

fn is_inside(folder: &Path, root: &Path) -> Result<bool> {
    let real = |path: &Path| path.canonicalize().map_err(|_| Error::NoFolder);
    Ok(real(folder)?.starts_with(real(root)?))
}

/// Windows does not rename a folder while an antivirus reads its new files, so it tries again.
fn rename(from: &Path, to: &Path) -> io::Result<()> {
    for _ in 0..RENAME_ATTEMPTS {
        match fs::rename(from, to) {
            Err(error) if error.kind() == ErrorKind::PermissionDenied => sleep(RENAME_PAUSE),
            result => return result,
        }
    }
    fs::rename(from, to)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_folder_has_the_name_of_the_mod() {
        for (name, expected) in [
            ("My mod", "My mod"),
            (" Ventus: Días? ", "Ventus- Días-"),
            ("..hidden.", "hidden"),
            ("ロクサス", "ロクサス"),
            (" . ", "Mod"),
        ] {
            assert_eq!(folder_name(name), expected);
        }
        assert_eq!(folder_name(&"long".repeat(40)).len(), MAX_NAME);
    }
}
