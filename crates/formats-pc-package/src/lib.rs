//! Independent bounded HED/PKG asset decoding and remastered-asset rebuilding.
//! See docs/formats/pc-hed-pkg.md for evidence, limits and unsupported cases.
mod decoding;
use sha2::{Digest as _, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use std::fs::File;
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::PathBuf;
use thiserror::Error;

pub const MAX_PACKAGE: u64 = 64 * 1024 * 1024 * 1024;
pub const MAX_PAYLOAD: u64 = 512 * 1024 * 1024;
const MAX_ENTRIES: u64 = 65_536;
const MAX_SECTIONS: u64 = 4096;

#[derive(Debug, Error)]
pub enum PackageError {
    #[error("PC package I/O: {0}")]
    Io(#[from] std::io::Error),
    #[error("invalid or unsupported PC package: {0}")]
    Invalid(&'static str),
    #[error("PC package resource limit exceeded")]
    Limit,
    #[error("PC package operation cancelled")]
    Cancelled,
    #[error("PC package content verification failed")]
    Verification,
    #[error("PC package target is missing, ambiguous or repeated")]
    Target,
}
type Result<T> = std::result::Result<T, PackageError>;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IndexEntry {
    pub hash: [u8; 16],
    pub offset: u64,
    pub stored_size: u32,
    pub original_size: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Index {
    entries: Vec<IndexEntry>,
    package_size: u64,
}

/// MD5 is a legacy path key, never a security or integrity check.
pub fn path_hash(path: &str) -> [u8; 16] {
    use md5::Digest;
    md5::Md5::digest(path.as_bytes()).into()
}

fn u32_at(bytes: &[u8], at: usize) -> u32 {
    u32::from_le_bytes(bytes[at..at + 4].try_into().expect("fixed field"))
}
fn checked_size(value: u64) -> Result<u32> {
    if value > i32::MAX as u64 {
        return Err(PackageError::Limit);
    }
    Ok(value as u32)
}
fn padded(value: u64) -> u64 {
    (value + 15) & !15
}
fn storage(code: i32, decoded: u32) -> Result<u64> {
    match code {
        -2 | -1 => Ok(padded(u64::from(decoded))),
        0.. if code % 16 == 0 => Ok(code as u64),
        _ => Err(PackageError::Invalid("storage code or alignment")),
    }
}

impl Index {
    /// Read only a bounded HED directory; PKG payloads are not read here.
    pub fn read(input: &mut (impl Read + Seek), package_size: u64) -> Result<Self> {
        let size = input.seek(SeekFrom::End(0))?;
        if size == 0 || size % 32 != 0 {
            return Err(PackageError::Invalid("HED length"));
        }
        if size / 32 > MAX_ENTRIES || package_size > MAX_PACKAGE {
            return Err(PackageError::Limit);
        }
        input.seek(SeekFrom::Start(0))?;
        let mut entries = Vec::with_capacity((size / 32) as usize);
        let mut hashes = BTreeSet::new();
        let mut ranges = Vec::new();
        for _ in 0..size / 32 {
            let mut bytes = [0; 32];
            input.read_exact(&mut bytes)?;
            let entry = IndexEntry {
                hash: bytes[..16].try_into().expect("fixed field"),
                offset: u64::from_le_bytes(bytes[16..24].try_into().expect("fixed field")),
                stored_size: u32_at(&bytes, 24),
                original_size: u32_at(&bytes, 28),
            };
            let end = entry
                .offset
                .checked_add(u64::from(entry.stored_size))
                .ok_or(PackageError::Limit)?;
            if !entry.offset.is_multiple_of(16)
                || !entry.stored_size.is_multiple_of(16)
                || end > package_size
            {
                return Err(PackageError::Invalid("HED span"));
            }
            checked_size(u64::from(entry.stored_size))?;
            if entry.stored_size != 0 {
                checked_size(u64::from(entry.original_size))?;
            }
            if !hashes.insert(entry.hash) {
                return Err(PackageError::Invalid("duplicate HED hash"));
            }
            ranges.push((entry.offset, end));
            entries.push(entry);
        }
        ranges.sort_unstable();
        if ranges.windows(2).any(|p| p[0].1 > p[1].0) {
            return Err(PackageError::Invalid("overlapping HED spans"));
        }
        Ok(Self {
            entries,
            package_size,
        })
    }
    pub fn entries(&self) -> &[IndexEntry] {
        &self.entries
    }
    pub fn package_size(&self) -> u64 {
        self.package_size
    }
    pub fn find(&self, path: &str) -> Option<usize> {
        let hash = path_hash(path);
        self.entries.iter().position(|e| e.hash == hash)
    }
    pub fn write(&self, output: &mut impl Write) -> Result<()> {
        for e in &self.entries {
            output.write_all(&e.hash)?;
            output.write_all(&e.offset.to_le_bytes())?;
            output.write_all(&e.stored_size.to_le_bytes())?;
            output.write_all(&e.original_size.to_le_bytes())?;
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Section {
    pub name: String,
    /// Absolute offset of stored bytes in the PKG, NOT descriptor's logical offset.
    pub physical_offset: u64,
    pub stored_size: u64,
    pub decoded_size: u32,
    pub storage_code: i32,
    record: [u8; 48],
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Bundle {
    header: [u8; 16],
    pub base_offset: u64,
    pub base_stored_size: u64,
    pub sections: Vec<Section>,
}

impl Bundle {
    /// Inspect one indexed bundle. Never reads the base or remastered payloads.
    pub fn read(input: &mut (impl Read + Seek), entry: &IndexEntry) -> Result<Self> {
        // Some observed HED records have zero span. Keep them opaque when
        // untouched; their offset is not permission to read an unbounded bundle.
        if entry.stored_size < 16 {
            return Err(PackageError::Invalid("empty indexed bundle"));
        }
        checked_size(u64::from(entry.stored_size))?;
        checked_size(u64::from(entry.original_size))?;
        let bound = entry
            .offset
            .checked_add(u64::from(entry.stored_size))
            .ok_or(PackageError::Limit)?;
        if bound > input.seek(SeekFrom::End(0))? {
            return Err(PackageError::Invalid("truncated bundle payload"));
        }
        input.seek(SeekFrom::Start(entry.offset))?;
        let mut header = [0; 16];
        input.read_exact(&mut header)?;
        let base_size = u32_at(&header, 0);
        if base_size != entry.original_size {
            return Err(PackageError::Invalid("base size differs from HED"));
        }
        let count = u64::from(u32_at(&header, 4));
        if count > MAX_SECTIONS {
            return Err(PackageError::Limit);
        }
        let table_size = 16 + count * 48;
        if table_size > u64::from(entry.stored_size) {
            return Err(PackageError::Invalid("truncated descriptor table"));
        }
        let base_stored_size = storage(u32_at(&header, 8) as i32, base_size)?;
        let base_offset = entry
            .offset
            .checked_add(table_size)
            .ok_or(PackageError::Limit)?;
        let mut physical = base_offset
            .checked_add(base_stored_size)
            .ok_or(PackageError::Limit)?;
        let end = entry
            .offset
            .checked_add(u64::from(entry.stored_size))
            .ok_or(PackageError::Limit)?;
        let mut logical = table_size + u64::from(base_size);
        let mut sections = Vec::with_capacity(count as usize);
        let mut names = BTreeSet::new();
        for _ in 0..count {
            let mut record = [0; 48];
            input.read_exact(&mut record)?;
            let name_end = record[..32]
                .iter()
                .position(|b| *b == 0)
                .ok_or(PackageError::Invalid("unterminated section name"))?;
            if name_end == 0
                || record[name_end..32].iter().any(|b| *b != 0)
                || record[..name_end]
                    .iter()
                    .any(|b| !b.is_ascii_graphic() || b"/\\:".contains(b))
            {
                return Err(PackageError::Invalid("section name"));
            }
            let name = String::from_utf8(record[..name_end].to_vec()).expect("validated ASCII");
            if !names.insert(name.to_ascii_lowercase()) {
                return Err(PackageError::Invalid("duplicate section name"));
            }
            if u64::from(u32_at(&record, 32)) != logical {
                return Err(PackageError::Invalid("noncontiguous logical offsets"));
            }
            let decoded_size = u32_at(&record, 40);
            checked_size(u64::from(decoded_size))?;
            let storage_code = u32_at(&record, 44) as i32;
            let stored_size = storage(storage_code, decoded_size)?;
            sections.push(Section {
                name,
                physical_offset: physical,
                stored_size,
                decoded_size,
                storage_code,
                record,
            });
            logical += u64::from(decoded_size);
            checked_size(logical)?;
            physical = physical
                .checked_add(stored_size)
                .ok_or(PackageError::Limit)?;
            if physical > end {
                return Err(PackageError::Invalid("payload outside bundle"));
            }
        }
        if physical != end {
            return Err(PackageError::Invalid("bundle span mismatch"));
        }
        Ok(Self {
            header,
            base_offset,
            base_stored_size,
            sections,
        })
    }

    /// Decoded length declared for the base asset.
    #[must_use]
    pub fn base_decoded_size(&self) -> u64 {
        u64::from(u32_at(&self.header, 0))
    }

    /// Storage mode recorded for the base asset.
    #[must_use]
    pub fn base_storage_code(&self) -> i32 {
        u32_at(&self.header, 8) as i32
    }

    /// Copies a base asset only when it is stored as independently verified
    /// plaintext. Other storage modes fail closed through this narrow API.
    pub fn copy_plaintext_base(
        &self,
        input: &mut (impl Read + Seek),
        output: &mut impl Write,
        control: &mut Control<'_>,
    ) -> Result<[u8; 32]> {
        if self.base_storage_code() != -2 {
            return Err(PackageError::Invalid("base asset is not plaintext"));
        }
        copy_range(
            input,
            output,
            self.base_offset,
            self.base_decoded_size(),
            control,
        )
    }

    /// Streams a decoded base asset from the three independently verified
    /// storage modes. Encoded prefixes and zlib payloads are bounded and
    /// cancellation is checked while decoded bytes are produced.
    pub fn copy_decoded_base(
        &self,
        input: &mut (impl Read + Seek),
        output: &mut impl Write,
        control: &mut Control<'_>,
    ) -> Result<[u8; 32]> {
        let decoded = self.base_decoded_size();
        if decoded > MAX_PAYLOAD || self.base_stored_size > MAX_PAYLOAD + 15 {
            return Err(PackageError::Limit);
        }
        match self.base_storage_code() {
            -2 => copy_range(input, output, self.base_offset, decoded, control),
            -1 => decoding::copy_encoded(
                input,
                output,
                self.base_offset,
                self.base_stored_size,
                decoded,
                &self.header,
                control,
            ),
            0.. => decoding::copy_encoded_zlib(
                input,
                output,
                self.base_offset,
                self.base_stored_size,
                decoded,
                &self.header,
                control,
            ),
            _ => Err(PackageError::Invalid("base storage code")),
        }
    }

    /// Streams one existing remastered section through the same independently
    /// verified storage modes as the base asset. Section lookup is exact and
    /// case-sensitive; no descriptor supplied by a caller is trusted.
    pub fn copy_decoded_section(
        &self,
        input: &mut (impl Read + Seek),
        name: &str,
        output: &mut impl Write,
        control: &mut Control<'_>,
    ) -> Result<[u8; 32]> {
        let section = self
            .sections
            .iter()
            .find(|section| section.name == name)
            .ok_or(PackageError::Target)?;
        let decoded = u64::from(section.decoded_size);
        if decoded > MAX_PAYLOAD || section.stored_size > MAX_PAYLOAD + 15 {
            return Err(PackageError::Limit);
        }
        match section.storage_code {
            -2 => copy_range(input, output, section.physical_offset, decoded, control),
            -1 => decoding::copy_encoded(
                input,
                output,
                section.physical_offset,
                section.stored_size,
                decoded,
                &self.header,
                control,
            ),
            0.. => decoding::copy_encoded_zlib(
                input,
                output,
                section.physical_offset,
                section.stored_size,
                decoded,
                &self.header,
                control,
            ),
            _ => Err(PackageError::Invalid("section storage code")),
        }
    }
}

/// Caller-owned, verified plaintext replacement staged outside the game.
pub struct Replacement {
    pub name: String,
    pub path: PathBuf,
    pub size: u64,
    pub sha256: [u8; 32],
}

/// Caller-owned, verified plaintext replacement for the complete base asset.
pub struct BaseReplacement {
    pub path: PathBuf,
    pub size: u64,
    pub sha256: [u8; 32],
}

/// Return false to cancel. Progress counts bytes streamed for this copy operation.
pub type Control<'a> = dyn FnMut(u64, u64) -> bool + 'a;
fn check(control: &mut Control<'_>, done: u64, total: u64) -> Result<()> {
    if !control(done, total) {
        return Err(PackageError::Cancelled);
    }
    Ok(())
}

pub fn copy_range(
    input: &mut (impl Read + Seek),
    output: &mut impl Write,
    offset: u64,
    length: u64,
    control: &mut Control<'_>,
) -> Result<[u8; 32]> {
    if length > MAX_PACKAGE {
        return Err(PackageError::Limit);
    }
    input.seek(SeekFrom::Start(offset))?;
    let mut hasher = Sha256::new();
    // Rebuilding multi-gigabyte packages is sequential I/O. Keep the buffer on
    // the heap and use fewer read/write calls without changing hash semantics.
    // Most assets are far smaller than one full buffer.
    let mut buffer = vec![0; length.clamp(1, 1024 * 1024) as usize];
    let mut done = 0;
    check(control, 0, length)?;
    while done < length {
        let take = (length - done).min(buffer.len() as u64) as usize;
        input.read_exact(&mut buffer[..take])?;
        output.write_all(&buffer[..take])?;
        hasher.update(&buffer[..take]);
        done += take as u64;
        check(control, done, length)?;
    }
    Ok(hasher.finalize().into())
}

/// Streams an affected pair into fresh, empty output streams. The caller owns
/// staging cleanup. Inputs must be immutable and must not alias either output.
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

/// Rebuilds section replacements and complete base-asset replacements together.
/// Base replacements are stored as bounded plaintext (`-2`); unchanged encoded
/// or compressed originals retain their exact stored bytes.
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
    if replacements.is_empty() && base_replacements.is_empty() {
        return Err(PackageError::Target);
    }
    let mut prepared = BTreeMap::new();
    let mut section_count = 0usize;
    let positions = replacements
        .keys()
        .chain(base_replacements.keys())
        .copied()
        .collect::<BTreeSet<_>>();
    for position in positions {
        check(control, 0, 0)?;
        let entry = index.entries.get(position).ok_or(PackageError::Target)?;
        let bundle = Bundle::read(input, entry)?;
        let edits = replacements
            .get(&position)
            .map(Vec::as_slice)
            .unwrap_or(&[]);
        let base = base_replacements.get(&position);
        section_count += bundle.sections.len();
        if section_count > 200_000 || edits.len() > bundle.sections.len() {
            return Err(PackageError::Limit);
        }
        let mut seen = BTreeSet::new();
        let base_stored_size = if let Some(base) = base {
            if base.size > MAX_PAYLOAD {
                return Err(PackageError::Limit);
            }
            checked_size(base.size)?;
            padded(base.size)
        } else {
            bundle.base_stored_size
        };
        let base_decoded_size = base.map_or(u64::from(entry.original_size), |edit| edit.size);
        let mut size = 16 + bundle.sections.len() as u64 * 48 + base_stored_size;
        let mut logical = 16 + bundle.sections.len() as u64 * 48 + base_decoded_size;
        if edits.is_empty() && base.is_none() {
            return Err(PackageError::Target);
        }
        for edit in edits {
            if edit.size > MAX_PAYLOAD {
                return Err(PackageError::Limit);
            }
            if !seen.insert(&edit.name) || !bundle.sections.iter().any(|s| s.name == edit.name) {
                return Err(PackageError::Target);
            }
        }
        for s in &bundle.sections {
            if let Some(edit) = edits.iter().find(|e| e.name == s.name) {
                size += padded(edit.size);
                logical += edit.size;
            } else {
                size += s.stored_size;
                logical += u64::from(s.decoded_size);
            }
        }
        checked_size(size)?;
        checked_size(logical)?;
        prepared.insert(position, (bundle, size));
    }
    let expected_size =
        prepared
            .iter()
            .try_fold(index.package_size, |size, (i, (_, new_size))| {
                size.checked_sub(u64::from(index.entries[*i].stored_size))
                    .and_then(|n| n.checked_add(*new_size))
                    .ok_or(PackageError::Limit)
            })?;
    if expected_size > MAX_PACKAGE {
        return Err(PackageError::Limit);
    }
    let mut output = index.clone();
    let mut order: Vec<_> = (0..index.entries.len()).collect();
    order.sort_by_key(|&i| index.entries[i].offset);
    let mut previous_end = 0;
    for position in order {
        let entry = &index.entries[position];
        copy_range(
            input,
            pkg,
            previous_end,
            entry.offset - previous_end,
            control,
        )?;
        output.entries[position].offset = pkg.stream_position()?;
        if let Some((bundle, size)) = prepared.get(&position) {
            let edits = replacements
                .get(&position)
                .map(Vec::as_slice)
                .unwrap_or(&[]);
            let base = base_replacements.get(&position);
            let mut header = bundle.header;
            let base_decoded_size = if let Some(edit) = base {
                let decoded = checked_size(edit.size)?;
                header[0..4].copy_from_slice(&decoded.to_le_bytes());
                header[8..12].copy_from_slice(&(-2i32).to_le_bytes());
                output.entries[position].original_size = decoded;
                edit.size
            } else {
                u64::from(entry.original_size)
            };
            pkg.write_all(&header)?;
            let mut logical = 16 + bundle.sections.len() as u64 * 48 + base_decoded_size;
            for s in &bundle.sections {
                let mut record = s.record;
                record[32..36].copy_from_slice(&checked_size(logical)?.to_le_bytes());
                if let Some(edit) = edits.iter().find(|e| e.name == s.name) {
                    record[40..44].copy_from_slice(&checked_size(edit.size)?.to_le_bytes());
                    record[44..48].copy_from_slice(&(-2i32).to_le_bytes());
                    logical += edit.size;
                } else {
                    logical += u64::from(s.decoded_size);
                }
                pkg.write_all(&record)?;
            }
            if let Some(edit) = base {
                let mut payload = File::open(&edit.path)?;
                if !payload.metadata()?.is_file() || payload.metadata()?.len() != edit.size {
                    return Err(PackageError::Verification);
                }
                if copy_range(&mut payload, pkg, 0, edit.size, control)? != edit.sha256 {
                    return Err(PackageError::Verification);
                }
                pkg.write_all(&[0xcd; 16][..(padded(edit.size) - edit.size) as usize])?;
            } else {
                copy_range(
                    input,
                    pkg,
                    bundle.base_offset,
                    bundle.base_stored_size,
                    control,
                )?;
            }
            for s in &bundle.sections {
                if let Some(edit) = edits.iter().find(|e| e.name == s.name) {
                    let mut payload = File::open(&edit.path)?;
                    if !payload.metadata()?.is_file() || payload.metadata()?.len() != edit.size {
                        return Err(PackageError::Verification);
                    }
                    if copy_range(&mut payload, pkg, 0, edit.size, control)? != edit.sha256 {
                        return Err(PackageError::Verification);
                    }
                    pkg.write_all(&[0xcd; 16][..(padded(edit.size) - edit.size) as usize])?;
                } else {
                    copy_range(input, pkg, s.physical_offset, s.stored_size, control)?;
                }
            }
            output.entries[position].stored_size = checked_size(*size)?;
        } else {
            copy_range(
                input,
                pkg,
                entry.offset,
                u64::from(entry.stored_size),
                control,
            )?;
        }
        previous_end = entry.offset + u64::from(entry.stored_size);
    }
    copy_range(
        input,
        pkg,
        previous_end,
        index.package_size - previous_end,
        control,
    )?;
    output.package_size = pkg.stream_position()?;
    if output.package_size != expected_size {
        return Err(PackageError::Verification);
    }
    output.write(hed)?;
    Ok(output)
}

#[cfg(test)]
mod tests;
