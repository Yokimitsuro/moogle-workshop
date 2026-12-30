//! Takes the files out of a download.

use sha2::{Digest as _, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::Path;
use zip::ZipArchive;

use crate::error::ToolError;
use crate::recipe::{System, relative};
use crate::record::sha256;

const MAX_FILES: usize = 100_000;
const MAX_TOTAL_BYTES: u64 = 16 * 1024 * 1024 * 1024;
const LINK: u32 = 0o120_000;

/// The files of a tool, already in their folder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Unpacked {
    pub files: BTreeMap<String, String>,
    pub program: Option<String>,
}

/// `name` is the name of the downloaded file, and `open` the program that the author says.
/// `progress` gets the files done and their total.
pub fn unpack(
    download: &Path,
    name: &str,
    open: Option<&str>,
    system: System,
    folder: &Path,
    progress: &dyn Fn(u64, u64),
) -> Result<Unpacked, ToolError> {
    fs::create_dir_all(folder)?;
    if !name.to_lowercase().ends_with(".zip") {
        let file = folder.join(name);
        fs::rename(download, &file)?;
        return Ok(Unpacked {
            files: BTreeMap::from([(name.to_owned(), sha256(&file)?)]),
            program: Some(name.to_owned()),
        });
    }
    let mut archive = ZipArchive::new(File::open(download)?)?;
    let (entries, size) = checked_entries(&mut archive)?;
    if fs2::available_space(folder)? < size {
        return Err(ToolError::NoSpace);
    }
    let top = only_folder(&entries);
    let total = entries.len() as u64;
    let mut files = BTreeMap::new();
    for (done, (index, path)) in entries.iter().enumerate() {
        progress(done as u64, total);
        let path = &path[top.len()..];
        files.insert(
            path.to_owned(),
            extract(&mut archive, *index, &folder.join(path))?,
        );
    }
    progress(total, total);
    let program = find_program(&files, top, open, system)?;
    Ok(Unpacked { files, program })
}

/// The place and the path of every file, and the size of all of them. Nothing is written until
/// all are safe.
fn checked_entries(
    archive: &mut ZipArchive<File>,
) -> Result<(Vec<(usize, String)>, u64), ToolError> {
    if archive.len() > MAX_FILES {
        return Err(ToolError::TooLarge);
    }
    let mut entries = Vec::new();
    let mut names = BTreeSet::new();
    let mut total = 0_u64;
    for index in 0..archive.len() {
        let entry = archive.by_index_raw(index)?;
        let unsafe_name = || ToolError::UnsafeName(entry.name().to_owned());
        let path = relative(entry.name().trim_end_matches(['/', '\\'])).ok_or_else(unsafe_name)?;
        let is_link = entry
            .unix_mode()
            .is_some_and(|mode| mode & 0o170_000 == LINK);
        if is_link || entry.encrypted() {
            return Err(unsafe_name());
        }
        if entry.is_dir() || entry.name().ends_with('\\') {
            continue;
        }
        if !names.insert(path.to_lowercase()) {
            return Err(unsafe_name());
        }
        total = total.saturating_add(entry.size());
        if total > MAX_TOTAL_BYTES {
            return Err(ToolError::TooLarge);
        }
        entries.push((index, path));
    }
    Ok((entries, total))
}

/// Many ZIP files have everything inside one folder. It is left out.
fn only_folder(entries: &[(usize, String)]) -> &str {
    let Some((_, first)) = entries.first() else {
        return "";
    };
    let Some(end) = first.find('/') else {
        return "";
    };
    let folder = &first[..=end];
    let has_all = entries.iter().all(|(_, path)| path.starts_with(folder));
    if has_all { folder } else { "" }
}

fn extract(
    archive: &mut ZipArchive<File>,
    index: usize,
    output: &Path,
) -> Result<String, ToolError> {
    let mut entry = archive.by_index(index)?;
    if let Some(parent) = output.parent() {
        fs::create_dir_all(parent)?;
    }
    let mut file = File::create_new(output)?;
    // The size in the ZIP can be false.
    let mut left = entry.size();
    let mut digest = Sha256::new();
    let mut buffer = vec![0; 256 * 1024];
    loop {
        let read = entry.read(&mut buffer)?;
        if read == 0 {
            break;
        }
        left = left.checked_sub(read as u64).ok_or(ToolError::TooLarge)?;
        digest.update(&buffer[..read]);
        file.write_all(&buffer[..read])?;
    }
    #[cfg(unix)]
    if entry.unix_mode().is_some_and(|mode| mode & 0o111 != 0) {
        use std::os::unix::fs::PermissionsExt as _;
        file.set_permissions(fs::Permissions::from_mode(0o755))?;
    }
    Ok(format!("{:x}", digest.finalize()))
}

/// The one that the author says, or the only one of the first folder.
fn find_program(
    files: &BTreeMap<String, String>,
    top: &str,
    open: Option<&str>,
    system: System,
) -> Result<Option<String>, ToolError> {
    let Some(open) = open else {
        let mut programs = files
            .keys()
            .filter(|path| !path.contains('/') && path.to_lowercase().ends_with(system.program()));
        let first = programs.next().cloned();
        return Ok(first.filter(|_| programs.next().is_none()));
    };
    let missing = || ToolError::MissingProgram(open.to_owned());
    let path = relative(open).ok_or_else(missing)?;
    // The author can write it with the folder that was left out.
    let short = path.strip_prefix(top).unwrap_or(&path);
    let found = [path.as_str(), short].into_iter().find_map(|wanted| {
        let mut names = files.keys();
        names.find(|name| name.eq_ignore_ascii_case(wanted))
    });
    found.cloned().map(Some).ok_or_else(missing)
}
