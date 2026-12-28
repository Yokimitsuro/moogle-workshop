//! Which parts of the memory of a game can be used.

use std::ops::Range;

pub const MAX_TRANSFER: usize = 4096;

#[derive(Clone, Debug)]
pub struct MemoryRange {
    /// It starts at the beginning of the program, not of the memory.
    pub rva: Range<u64>,
    pub writable: bool,
}

/// The memory of a game that can be used. The adapter of the game decides it, not a script.
#[derive(Clone, Debug)]
pub struct MemoryPolicy {
    ranges: Vec<MemoryRange>,
    image_size: u64,
}

impl MemoryPolicy {
    pub fn new(image_size: u64, mut ranges: Vec<MemoryRange>) -> Result<Self, String> {
        if image_size == 0 || ranges.is_empty() || ranges.len() > 256 {
            return Err("Missing or excessive memory ranges".into());
        }
        ranges.sort_by_key(|r| r.rva.start);
        for (i, range) in ranges.iter().enumerate() {
            if range.rva.start >= range.rva.end
                || range.rva.end > image_size
                || (i > 0 && ranges[i - 1].rva.end > range.rva.start)
            {
                return Err("Invalid or overlapping memory ranges".into());
            }
        }
        Ok(Self { ranges, image_size })
    }
    pub fn check(&self, rva: u64, length: usize, write: bool) -> Result<(), String> {
        if length == 0 || length > MAX_TRANSFER {
            return Err("Invalid memory transfer size".into());
        }
        let end = rva
            .checked_add(length as u64)
            .ok_or("Memory address overflow")?;
        if !self
            .ranges
            .iter()
            .any(|r| r.rva.start <= rva && end <= r.rva.end && (!write || r.writable))
        {
            return Err("Address outside the game adapter's allowed memory ranges".into());
        }
        Ok(())
    }
    pub fn image_size(&self) -> u64 {
        self.image_size
    }
    pub fn permits_writes(&self) -> bool {
        self.ranges.iter().any(|r| r.writable)
    }
}
