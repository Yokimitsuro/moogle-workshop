//! Writes a package with some files replaced.

use crate::bundle::{Bundle, HEADER_BYTES, RECORD_BYTES};
use crate::copy::{Control, check, copy_range};
use crate::error::{PackageError, Result};
use crate::index::Index;
use crate::size::{checked_size, padded};
use crate::{MAX_PACKAGE, MAX_PAYLOAD};
use std::collections::{BTreeMap, BTreeSet};
use std::fs::File;
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};

const MAX_CHANGED_SECTIONS: usize = 200_000;
/// New files are stored as they are, without compressing them.
const PLAIN: [u8; 4] = (-2_i32).to_le_bytes();

/// A new section. The file is outside the game.
pub struct Replacement {
    pub name: String,
    pub path: PathBuf,
    pub size: u64,
    pub sha256: [u8; 32],
}

/// A new base. The file is outside the game.
pub struct BaseReplacement {
    pub path: PathBuf,
    pub size: u64,
    pub sha256: [u8; 32],
}

/// Writes the package with new sections. See [`rebuild_with_base`].
pub fn rebuild(
    index: &Index,
    input: &mut (impl Read + Seek),
    replacements: &BTreeMap<usize, Vec<Replacement>>,
    hed: &mut (impl Write + Seek),
    pkg: &mut (impl Write + Seek),
    control: &mut Control<'_>,
) -> Result<Index> {
    rebuild_with_base(
        index,
        input,
        replacements,
        &BTreeMap::new(),
        hed,
        pkg,
        control,
    )
}

/// Writes the package with new sections and new bases, by their position in the index. The rest
/// is copied as it is. `hed` and `pkg` must be empty files, and the caller deletes them if this
/// fails.
pub fn rebuild_with_base(
    index: &Index,
    input: &mut (impl Read + Seek),
    replacements: &BTreeMap<usize, Vec<Replacement>>,
    base_replacements: &BTreeMap<usize, BaseReplacement>,
    hed: &mut (impl Write + Seek),
    pkg: &mut (impl Write + Seek),
    control: &mut Control<'_>,
) -> Result<Index> {
    if input.seek(SeekFrom::End(0))? != index.package_size {
        return Err(PackageError::Verification);
    }
    if hed.seek(SeekFrom::End(0))? != 0 || pkg.seek(SeekFrom::End(0))? != 0 {
        return Err(PackageError::Invalid("output is not empty"));
    }
    let changes = read_changes(index, input, replacements, base_replacements, control)?;
    let expected_size = new_package_size(index, &changes)?;
    let mut output = index.clone();
    let mut order: Vec<_> = (0..index.entries.len()).collect();
    order.sort_by_key(|&position| index.entries[position].offset);
    let mut previous_end = 0;
    for position in order {
        let entry = &index.entries[position];
        let new_entry = &mut output.entries[position];
        // There can be data between two files.
        let gap = entry.offset - previous_end;
        copy_range(input, pkg, previous_end, gap, control)?;
        new_entry.offset = pkg.stream_position()?;
        if let Some(change) = changes.get(&position) {
            change.write(input, pkg, control)?;
            new_entry.original_size = checked_size(change.base_size())?;
            new_entry.stored_size = checked_size(change.stored_size())?;
        } else {
            let size = u64::from(entry.stored_size);
            copy_range(input, pkg, entry.offset, size, control)?;
        }
        previous_end = entry.end()?;
    }
    let rest = index.package_size - previous_end;
    copy_range(input, pkg, previous_end, rest, control)?;
    output.package_size = pkg.stream_position()?;
    if output.package_size != expected_size {
        return Err(PackageError::Verification);
    }
    output.write(hed)?;
    Ok(output)
}

/// Checks everything before writing.
fn read_changes<'a>(
    index: &Index,
    input: &mut (impl Read + Seek),
    replacements: &'a BTreeMap<usize, Vec<Replacement>>,
    base_replacements: &'a BTreeMap<usize, BaseReplacement>,
    control: &mut Control<'_>,
) -> Result<BTreeMap<usize, Change<'a>>> {
    let positions = replacements
        .keys()
        .chain(base_replacements.keys())
        .copied()
        .collect::<BTreeSet<_>>();
    if positions.is_empty() {
        return Err(PackageError::Target);
    }
    let mut changes = BTreeMap::new();
    let mut section_count = 0;
    for position in positions {
        check(control, 0, 0)?;
        let entry = index.entries.get(position).ok_or(PackageError::Target)?;
        let change = Change {
            bundle: Bundle::read(input, entry)?,
            base: base_replacements.get(&position),
            sections: replacements.get(&position).map_or(&[], Vec::as_slice),
        };
        section_count += change.bundle.sections.len();
        if section_count > MAX_CHANGED_SECTIONS {
            return Err(PackageError::Limit);
        }
        change.check()?;
        changes.insert(position, change);
    }
    Ok(changes)
}

fn new_package_size(index: &Index, changes: &BTreeMap<usize, Change<'_>>) -> Result<u64> {
    let mut size = index.package_size;
    for (position, change) in changes {
        size -= u64::from(index.entries[*position].stored_size);
        size += change.stored_size();
    }
    if size > MAX_PACKAGE {
        return Err(PackageError::Limit);
    }
    Ok(size)
}

/// The new contents of a file of the package.
struct Change<'a> {
    bundle: Bundle,
    base: Option<&'a BaseReplacement>,
    sections: &'a [Replacement],
}

impl Change<'_> {
    fn check(&self) -> Result<()> {
        let sections = &self.bundle.sections;
        if self.sections.len() > sections.len() {
            return Err(PackageError::Limit);
        }
        if self.sections.is_empty() && self.base.is_none() {
            return Err(PackageError::Target);
        }
        if self.base.is_some_and(|base| base.size > MAX_PAYLOAD) {
            return Err(PackageError::Limit);
        }
        let mut names = BTreeSet::new();
        for Replacement { name, size, .. } in self.sections {
            if *size > MAX_PAYLOAD {
                return Err(PackageError::Limit);
            }
            if !names.insert(name) || !sections.iter().any(|section| section.name == *name) {
                return Err(PackageError::Target);
            }
        }
        checked_size(self.stored_size())?;
        checked_size(self.decoded_size())?;
        Ok(())
    }

    fn section(&self, name: &str) -> Option<&Replacement> {
        self.sections.iter().find(|section| section.name == name)
    }

    fn base_size(&self) -> u64 {
        self.base
            .map_or_else(|| self.bundle.base_decoded_size(), |base| base.size)
    }

    fn table_size(&self) -> u64 {
        HEADER_BYTES + self.bundle.sections.len() as u64 * RECORD_BYTES
    }

    fn stored_size(&self) -> u64 {
        let base = self
            .base
            .map_or(self.bundle.base_stored_size, |base| padded(base.size));
        let sections = self.bundle.sections.iter();
        let sections = sections.map(|section| {
            self.section(&section.name)
                .map_or(section.stored_size, |new| padded(new.size))
        });
        self.table_size() + base + sections.sum::<u64>()
    }

    fn decoded_size(&self) -> u64 {
        let sections = self.bundle.sections.iter();
        let sections = sections.map(|section| {
            self.section(&section.name)
                .map_or(section.decoded_size.into(), |new| new.size)
        });
        self.table_size() + self.base_size() + sections.sum::<u64>()
    }

    fn write(
        &self,
        input: &mut (impl Read + Seek),
        pkg: &mut impl Write,
        control: &mut Control<'_>,
    ) -> Result<()> {
        self.write_table(pkg)?;
        let bundle = &self.bundle;
        if let Some(base) = self.base {
            copy_file(&base.path, base.size, base.sha256, pkg, control)?;
        } else {
            let size = bundle.base_stored_size;
            copy_range(input, pkg, bundle.base_offset, size, control)?;
        }
        for section in &bundle.sections {
            if let Some(new) = self.section(&section.name) {
                copy_file(&new.path, new.size, new.sha256, pkg, control)?;
            } else {
                let size = section.stored_size;
                copy_range(input, pkg, section.physical_offset, size, control)?;
            }
        }
        Ok(())
    }

    fn write_table(&self, pkg: &mut impl Write) -> Result<()> {
        let mut header = self.bundle.header;
        if let Some(base) = self.base {
            header[0..4].copy_from_slice(&checked_size(base.size)?.to_le_bytes());
            header[8..12].copy_from_slice(&PLAIN);
        }
        pkg.write_all(&header)?;
        let mut logical = self.table_size() + self.base_size();
        for section in &self.bundle.sections {
            let mut record = section.record;
            record[32..36].copy_from_slice(&checked_size(logical)?.to_le_bytes());
            if let Some(new) = self.section(&section.name) {
                record[40..44].copy_from_slice(&checked_size(new.size)?.to_le_bytes());
                record[44..48].copy_from_slice(&PLAIN);
                logical += new.size;
            } else {
                logical += u64::from(section.decoded_size);
            }
            pkg.write_all(&record)?;
        }
        Ok(())
    }
}

/// Copies a new file, if it is the one that was checked before.
fn copy_file(
    path: &Path,
    size: u64,
    sha256: [u8; 32],
    pkg: &mut impl Write,
    control: &mut Control<'_>,
) -> Result<()> {
    let mut file = File::open(path)?;
    let metadata = file.metadata()?;
    if !metadata.is_file() || metadata.len() != size {
        return Err(PackageError::Verification);
    }
    if copy_range(&mut file, pkg, 0, size, control)? != sha256 {
        return Err(PackageError::Verification);
    }
    pkg.write_all(&[0xcd; 16][..(padded(size) - size) as usize])?;
    Ok(())
}
