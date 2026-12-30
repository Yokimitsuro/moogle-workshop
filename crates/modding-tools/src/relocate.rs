//! Takes the tools to another folder.

use std::fs;
use std::path::{Path, PathBuf};
use tempfile::TempDir;

use crate::error::ToolError;
use crate::folder::{OLD, REMOVED, ToolFolder, rename};

/// Gets the bytes done and their total. `false` stops it.
pub type Progress<'a> = dyn FnMut(u64, u64) -> bool + 'a;

/// Copies of the tools, ready to be used. Without `finish`, they are deleted.
pub struct Relocation {
    from: PathBuf,
    to: PathBuf,
    copies: Vec<Copy>,
}

struct Copy {
    /// The folder of the tool.
    name: String,
    title: String,
    folder: TempDir,
}

impl ToolFolder {
    /// What the tools take, with the files that they made.
    pub fn size(&self) -> u64 {
        size(self.root())
    }

    /// Copies all the tools, with the files that they made. The old ones do not change yet.
    pub fn copy_to(
        &self,
        target: &ToolFolder,
        progress: &mut Progress<'_>,
    ) -> Result<Relocation, ToolError> {
        let (from, to) = (self.root(), target.root());
        let mut relocation = Relocation {
            from: from.to_owned(),
            to: to.to_owned(),
            copies: Vec::new(),
        };
        let is_same = |from: PathBuf| to.canonicalize().is_ok_and(|to| to == from);
        if from.canonicalize().is_ok_and(is_same) {
            return Ok(relocation);
        }
        self.recover()?;
        let mut tools = Vec::new();
        for tool in self.installed()? {
            let name = ToolFolder::name_of(&tool.repository)?;
            if to.join(&name).exists() {
                return Err(ToolError::AlreadyThere(tool.title));
            }
            // An open tool is found before copying anything.
            let aside = from.join(format!("{OLD}{name}"));
            rename(&from.join(&name), &aside).map_err(|_| ToolError::InUse(tool.title.clone()))?;
            rename(&aside, &from.join(&name))?;
            tools.push((name, tool.title));
        }
        let total = tools.iter().map(|(name, _)| size(&from.join(name))).sum();
        let mut copying = Copying {
            done: 0,
            total,
            progress,
        };
        for (name, title) in tools {
            let folder = target.prepare()?;
            copying.folder(&from.join(&name), folder.path())?;
            relocation.copies.push(Copy {
                name,
                title,
                folder,
            });
        }
        Ok(relocation)
    }
}

impl Relocation {
    /// Puts the copies in their place. `save` remembers the new folder, and then the old tools
    /// are deleted. If something fails, everything is as it was.
    pub fn finish(mut self, save: impl FnOnce() -> std::io::Result<()>) -> Result<(), ToolError> {
        let mut placed = Vec::new();
        let mut copies = std::mem::take(&mut self.copies).into_iter();
        let done = copies
            .try_for_each(|copy| {
                placed.push(self.place(copy)?);
                Ok(())
            })
            .and_then(|()| Ok(save()?));
        if let Err(error) = done {
            for name in placed {
                let _ = fs::remove_dir_all(self.to.join(&name));
                let _ = rename(&self.aside(&name), &self.from.join(&name));
            }
            return Err(error);
        }
        // The new ones are already in use: what cannot be deleted does not matter.
        for name in placed {
            let removed = self.from.join(format!("{REMOVED}{name}"));
            let _ = rename(&self.aside(&name), &removed);
            let _ = fs::remove_dir_all(removed);
        }
        let _ = fs::remove_dir(&self.from);
        Ok(())
    }

    /// If it is interrupted, the old tool is found here the next time.
    fn aside(&self, name: &str) -> PathBuf {
        self.from.join(format!("{OLD}{name}"))
    }

    fn place(&self, copy: Copy) -> Result<String, ToolError> {
        let (old, aside) = (self.from.join(&copy.name), self.aside(&copy.name));
        rename(&old, &aside).map_err(|_| ToolError::InUse(copy.title))?;
        if let Err(error) = rename(copy.folder.path(), &self.to.join(&copy.name)) {
            rename(&aside, &old)?;
            return Err(error.into());
        }
        // It has another name now, so there is nothing to delete.
        let _ = copy.folder.keep();
        Ok(copy.name)
    }
}

impl Drop for Relocation {
    fn drop(&mut self) {
        self.copies.clear();
        // Only if it has nothing.
        let _ = fs::remove_dir(&self.to);
    }
}

struct Copying<'a, 'b> {
    done: u64,
    total: u64,
    progress: &'a mut Progress<'b>,
}

impl Copying<'_, '_> {
    /// The links are left out, as in an update.
    fn folder(&mut self, from: &Path, to: &Path) -> Result<(), ToolError> {
        for entry in fs::read_dir(from)? {
            let entry = entry?;
            let kind = entry.file_type()?;
            let target = to.join(entry.file_name());
            if kind.is_dir() {
                fs::create_dir(&target)?;
                self.folder(&entry.path(), &target)?;
            } else if kind.is_file() {
                self.file(&entry.path(), entry.metadata()?.len(), &target)?;
            }
        }
        Ok(())
    }

    fn file(&mut self, from: &Path, size: u64, to: &Path) -> Result<(), ToolError> {
        // In the same disk there is nothing to copy.
        if fs::hard_link(from, to).is_err() {
            let folder = to.parent().unwrap_or(to);
            if fs2::available_space(folder)? < self.total.saturating_sub(self.done) {
                return Err(ToolError::NoSpace);
            }
            fs::copy(from, to)?;
        }
        self.done += size;
        if (self.progress)(self.done, self.total) {
            Ok(())
        } else {
            Err(ToolError::Cancelled)
        }
    }
}

fn size(folder: &Path) -> u64 {
    let entries = fs::read_dir(folder).into_iter().flatten().flatten();
    entries
        .map(|entry| match entry.file_type() {
            Ok(kind) if kind.is_dir() => size(&entry.path()),
            Ok(kind) if kind.is_file() => entry.metadata().map_or(0, |metadata| metadata.len()),
            _ => 0,
        })
        .sum()
}
