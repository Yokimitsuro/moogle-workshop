//! The list of files of a ZIP, without the files.

use std::io::{self, Read, Seek, SeekFrom};

/// The start of each file inside a ZIP. The library asks for it, but all that it says is also in
/// the list.
const FILE_HEADER: [u8; 30] = {
    let mut header = [0; 30];
    header[0] = b'P';
    header[1] = b'K';
    header[2] = 3;
    header[3] = 4;
    header
};

/// A ZIP of which only the end is known. Reading what the files have inside is not possible.
pub(crate) struct Directory<'a> {
    pub size: u64,
    pub end: &'a [u8],
    pub position: u64,
    /// Where the last jump went.
    pub jump: u64,
}

impl<'a> Directory<'a> {
    pub fn new(size: u64, end: &'a [u8]) -> Self {
        Self {
            size,
            end,
            position: 0,
            jump: 0,
        }
    }
}

impl Read for Directory<'_> {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        let start = self.size - self.end.len() as u64;
        let count = if let Some(offset) = self.position.checked_sub(start) {
            let mut known = self.end.get(offset as usize..).unwrap_or_default();
            known.read(buffer)?
        } else {
            let left = usize::try_from(start - self.position).unwrap_or(usize::MAX);
            let count = buffer.len().min(left);
            let header = FILE_HEADER.get((self.position - self.jump) as usize..);
            let header = header.unwrap_or_default();
            let known = header.len().min(count);
            buffer[..known].copy_from_slice(&header[..known]);
            buffer[known..count].fill(0);
            count
        };
        self.position += count as u64;
        Ok(count)
    }
}

impl Seek for Directory<'_> {
    fn seek(&mut self, place: SeekFrom) -> io::Result<u64> {
        let position = match place {
            SeekFrom::Start(position) => Some(position),
            SeekFrom::Current(change) => self.position.checked_add_signed(change),
            SeekFrom::End(change) => self.size.checked_add_signed(change),
        };
        self.position = position.ok_or(io::ErrorKind::InvalidInput)?;
        self.jump = self.position;
        Ok(self.position)
    }
}
