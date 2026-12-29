//! Decides where the files of the mods go in the copy of the ROM.

use moogle_domain::{AssetTarget, ContentRef, PatchAction, PatchPlan};
use std::collections::BTreeMap;

use crate::error::{Error, Result};
use crate::rom::{CAPACITY, Place, Rom};

/// The files of a game start at multiples of this number.
const ALIGNMENT: u64 = 0x200;
/// The biggest cartridge has 512 MiB. The header has the number of times that 128 KiB doubles.
const SMALLEST: u64 = 128 * 1024;
const MAX_CAPACITY: u8 = 12;

/// The new files by their number in the ROM.
pub(crate) type Changes<'a> = BTreeMap<usize, &'a ContentRef>;

/// The last mod of a plan is the most important, so its files stay.
pub(crate) fn read_plan<'a>(rom: &Rom, plan: &'a PatchPlan) -> Result<Changes<'a>> {
    let mut changes = Changes::new();
    for operation in plan.operations() {
        let (AssetTarget::Path(path), PatchAction::Add(content) | PatchAction::Replace(content)) =
            (&operation.target, &operation.action)
        else {
            return Err(Error::Unsupported(format!("{:?}", operation.target)));
        };
        let file = rom
            .find(path.as_str())
            .ok_or_else(|| Error::MissingFile(path.to_string()))?;
        changes.insert(file, content);
    }
    Ok(changes)
}

#[derive(Debug)]
pub(crate) struct Layout {
    /// The place of each new file.
    pub places: BTreeMap<usize, Place>,
    /// Where the last file ends.
    pub end: u32,
    /// The capacity of the cartridge, as the header has it.
    pub capacity: u8,
}

impl Layout {
    /// A file that fits where the original was goes there. The others go after everything else.
    pub fn new(rom: &Rom, changes: &Changes<'_>) -> Result<Self> {
        let ends = rom.places.iter().map(|place| place.end);
        let mut end = u64::from(rom.used()?.max(ends.max().unwrap_or(0)));
        let mut places = BTreeMap::new();
        for (&file, content) in changes {
            let original = rom.places[file];
            let fits = content.size <= u64::from(original.size()) && !is_shared(rom, file);
            let start = if fits {
                u64::from(original.start)
            } else {
                end = end.next_multiple_of(ALIGNMENT);
                end
            };
            let place = Place {
                start: to_u32(start)?,
                end: to_u32(start.saturating_add(content.size))?,
            };
            end = end.max(u64::from(place.end));
            places.insert(file, place);
        }
        let mut capacity = rom.header[CAPACITY];
        while capacity <= MAX_CAPACITY && SMALLEST << capacity < end {
            capacity += 1;
        }
        if capacity > MAX_CAPACITY {
            return Err(Error::Full);
        }
        Ok(Self {
            places,
            end: to_u32(end)?,
            capacity,
        })
    }
}

/// Whether another file uses the same bytes.
fn is_shared(rom: &Rom, file: usize) -> bool {
    let place = rom.places[file];
    let mut others = rom.places.iter().enumerate();
    others.any(|(other, used)| other != file && used.overlaps(place))
}

fn to_u32(number: u64) -> Result<u32> {
    u32::try_from(number).map_err(|_| Error::Full)
}
