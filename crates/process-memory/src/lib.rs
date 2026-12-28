//! Privileged leaf, never linked into the Lua worker's capability surface.
//! The trusted game adapter supplies the expected executable digest and RVA
//! allowlist; neither is inferred from scripts or arbitrary renderer input.
#![deny(unsafe_code)]

use std::ops::Range;
pub const MAX_TRANSFER: usize = 4096;

#[derive(Clone, Debug)]
pub struct MemoryRange {
    pub rva: Range<u64>,
    pub writable: bool,
}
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

#[cfg(windows)]
#[allow(unsafe_code)]
mod windows;
#[cfg(windows)]
pub use windows::ProcessMemory;
#[cfg(windows)]
#[allow(unsafe_code)]
mod running;
#[cfg(windows)]
pub use running::{Program, end_program, program_path, programs, running_programs, wait_for_exit};

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn transfers_must_fit_one_explicit_range() {
        let p = MemoryPolicy::new(
            1024,
            vec![
                MemoryRange {
                    rva: 16..32,
                    writable: false,
                },
                MemoryRange {
                    rva: 32..64,
                    writable: true,
                },
            ],
        )
        .unwrap();
        assert!(p.check(16, 8, false).is_ok());
        assert!(p.check(16, 1, true).is_err());
        assert!(p.check(28, 8, false).is_err());
        assert!(p.check(32, 4, true).is_ok());
        assert!(p.check(63, 2, true).is_err());
        assert!(p.check(u64::MAX, 8, false).is_err());
        assert!(p.check(32, 0, false).is_err());
        assert!(p.check(32, MAX_TRANSFER + 1, false).is_err());
    }
    #[test]
    fn refuses_overlaps_and_ranges_outside_image() {
        for ranges in [
            vec![],
            vec![MemoryRange {
                rva: 10..10,
                writable: true,
            }],
            vec![MemoryRange {
                rva: 10..65,
                writable: false,
            }],
            vec![
                MemoryRange {
                    rva: 10..20,
                    writable: false,
                },
                MemoryRange {
                    rva: 19..30,
                    writable: true,
                },
            ],
        ] {
            assert!(MemoryPolicy::new(64, ranges).is_err());
        }
    }
}
