//! Decodes the data that the packages hide.

use crate::copy::{Control, check};
use crate::error::{PackageError, Result};
use flate2::read::ZlibDecoder;
use sha2::{Digest as _, Sha256};
use std::cell::{Cell, RefCell};
use std::error::Error as StdError;
use std::fmt::{Display, Formatter};
use std::io::{Read, Seek, SeekFrom, Write};

const PREFIX_BYTES: u64 = 256;
const STREAM_BUFFER: usize = 64 * 1024;
const ROUND_KEYS: usize = 11;
/// Compressed data can have some more bytes at the end, to fill the last block.
const BLOCK: u64 = 16;

/// How this table was obtained is in `docs/formats/pc-hed-pkg.md`.
const SUBSTITUTION: [u8; 256] = [
    0x7e, 0x88, 0x97, 0x55, 0x0b, 0x06, 0xf1, 0x08, 0xeb, 0xbb, 0x14, 0x1c, 0xd8, 0x7a, 0xec, 0x41,
    0x34, 0xb2, 0xa3, 0x46, 0xef, 0x6b, 0xfe, 0xe1, 0xcf, 0x53, 0xa5, 0x05, 0x12, 0xd2, 0x8e, 0x52,
    0x4a, 0x80, 0xe9, 0x81, 0xb0, 0xf0, 0xb4, 0x9c, 0xff, 0x0f, 0x15, 0x13, 0xda, 0x73, 0x4e, 0x77,
    0xbe, 0xd7, 0x30, 0xe5, 0xf6, 0x5a, 0x11, 0x37, 0x67, 0xbc, 0x83, 0x6f, 0x27, 0x76, 0xd0, 0xcd,
    0x69, 0x0d, 0x2e, 0x51, 0x42, 0x90, 0xb8, 0xb6, 0x4c, 0xad, 0xce, 0x5b, 0x1a, 0x1f, 0xf5, 0xaf,
    0x01, 0xf8, 0x5e, 0x3a, 0x6e, 0x68, 0x8b, 0xe8, 0x9f, 0xc9, 0xd9, 0x26, 0x92, 0x29, 0xc8, 0x33,
    0x98, 0x32, 0x54, 0xd4, 0x44, 0x25, 0x66, 0xac, 0x5f, 0x99, 0x21, 0xe4, 0x8f, 0x1d, 0xc2, 0xd5,
    0xa4, 0x62, 0xf9, 0x02, 0x61, 0xde, 0x59, 0xe7, 0x07, 0x9a, 0xfa, 0x2f, 0x95, 0x3f, 0x86, 0xd3,
    0x78, 0xa7, 0x75, 0xed, 0xd6, 0x2d, 0x64, 0x87, 0xbd, 0xc7, 0xc1, 0xaa, 0xf2, 0x8c, 0x17, 0xcb,
    0x31, 0x8a, 0xc3, 0xcc, 0x04, 0xee, 0x6a, 0xab, 0x5c, 0x22, 0x70, 0xca, 0x9e, 0x71, 0x6d, 0x85,
    0x45, 0x5d, 0xb9, 0xa9, 0xa6, 0x10, 0x47, 0xfb, 0x82, 0x7d, 0x84, 0x7b, 0xc6, 0xe2, 0x38, 0xfc,
    0x2b, 0x0e, 0x20, 0x9d, 0xc5, 0xf3, 0x39, 0xa8, 0xa0, 0x65, 0x58, 0x43, 0x7c, 0xe3, 0x36, 0x18,
    0x72, 0x49, 0x79, 0xae, 0xd1, 0x74, 0x40, 0xc4, 0x91, 0x4f, 0x24, 0x63, 0xbf, 0xba, 0x23, 0x96,
    0x50, 0xb3, 0x57, 0xdf, 0x1e, 0x03, 0x48, 0x7f, 0x35, 0x4d, 0x3e, 0xe6, 0xa1, 0xdd, 0x09, 0x3c,
    0x3d, 0x3b, 0x56, 0x8d, 0x93, 0x2a, 0x9b, 0x4b, 0x0c, 0x28, 0xb1, 0xe0, 0x60, 0x89, 0x19, 0xdb,
    0x2c, 0xf7, 0x6c, 0xb5, 0x1b, 0x94, 0xc0, 0xdc, 0xea, 0xb7, 0x0a, 0xf4, 0x16, 0xfd, 0xa2, 0x00,
];

#[derive(Debug)]
struct CancelledIo;

impl Display for CancelledIo {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("PC package operation cancelled")
    }
}

impl StdError for CancelledIo {}

struct StreamProgress<'a> {
    control: RefCell<&'a mut Control<'a>>,
    input_done: Cell<u64>,
    output_done: Cell<u64>,
    total: u64,
}

impl<'a> StreamProgress<'a> {
    fn new(control: &'a mut Control<'a>, input: u64, output: u64) -> Result<Self> {
        let total = input.checked_add(output).ok_or(PackageError::Limit)?;
        Ok(Self {
            control: RefCell::new(control),
            input_done: Cell::new(0),
            output_done: Cell::new(0),
            total,
        })
    }

    fn report(&self) -> Result<()> {
        let done = self
            .input_done
            .get()
            .checked_add(self.output_done.get())
            .ok_or(PackageError::Limit)?;
        let mut control = self.control.borrow_mut();
        check(&mut **control, done, self.total)
    }

    fn input(&self, done: u64) -> std::io::Result<()> {
        self.input_done.set(done);
        self.report()
            .map_err(|_| std::io::Error::other(CancelledIo))
    }

    fn output(&self, done: u64) -> Result<()> {
        self.output_done.set(done);
        self.report()
    }
}

struct EncodedReader<'input, 'progress, 'control, R> {
    input: &'input mut R,
    remaining: u64,
    position: u64,
    mask: [u8; 16],
    progress: &'progress StreamProgress<'control>,
}

impl<R: Read> Read for EncodedReader<'_, '_, '_, R> {
    fn read(&mut self, output: &mut [u8]) -> std::io::Result<usize> {
        if self.remaining == 0 || output.is_empty() {
            return Ok(0);
        }
        let take = output.len().min(STREAM_BUFFER).min(self.remaining as usize);
        let read = self.input.read(&mut output[..take])?;
        if read == 0 {
            return Err(std::io::Error::new(
                std::io::ErrorKind::UnexpectedEof,
                "encoded package payload ended early",
            ));
        }
        for (index, value) in output[..read].iter_mut().enumerate() {
            let at = self.position + index as u64;
            if at < PREFIX_BYTES {
                *value ^= self.mask[at as usize % self.mask.len()];
            }
        }
        self.position += read as u64;
        self.remaining -= read as u64;
        self.progress.input(self.position)?;
        Ok(read)
    }
}

/// Copies data whose first bytes are encoded.
pub(crate) fn copy_encoded(
    input: &mut (impl Read + Seek),
    output: &mut impl Write,
    offset: u64,
    decoded: u64,
    seed: &[u8; 16],
    control: &mut Control<'_>,
) -> Result<[u8; 32]> {
    input.seek(SeekFrom::Start(offset))?;
    let progress = StreamProgress::new(control, decoded, decoded)?;
    progress.report()?;
    let reader = EncodedReader {
        input,
        remaining: decoded,
        position: 0,
        mask: derive_mask(seed),
        progress: &progress,
    };
    copy_exact(&mut { reader }, output, decoded, decoded, &progress).map_err(map_cancelled)
}

/// The same, but it is also compressed.
pub(crate) fn copy_encoded_zlib(
    input: &mut (impl Read + Seek),
    output: &mut impl Write,
    offset: u64,
    stored: u64,
    decoded: u64,
    seed: &[u8; 16],
    control: &mut Control<'_>,
) -> Result<[u8; 32]> {
    input.seek(SeekFrom::Start(offset))?;
    let progress = StreamProgress::new(control, stored, decoded)?;
    progress.report()?;
    let reader = EncodedReader {
        input,
        remaining: stored,
        position: 0,
        mask: derive_mask(seed),
        progress: &progress,
    };
    let mut decoder = ZlibDecoder::new(reader);
    let digest = copy_exact(
        &mut decoder,
        output,
        decoded,
        decoded.next_multiple_of(BLOCK),
        &progress,
    )
    .map_err(|error| match error {
        PackageError::Io(error) => match error.kind() {
            _ if is_cancelled(&error) => PackageError::Cancelled,
            std::io::ErrorKind::InvalidData
            | std::io::ErrorKind::InvalidInput
            | std::io::ErrorKind::UnexpectedEof
            | std::io::ErrorKind::Other => PackageError::Invalid("compressed base asset"),
            _ => PackageError::Io(error),
        },
        other => other,
    })?;
    let mut reader = decoder.into_inner();
    let mut discard = [0_u8; STREAM_BUFFER];
    loop {
        let read = reader.read(&mut discard).map_err(map_io)?;
        if read == 0 {
            break;
        }
    }
    progress.report()?;
    Ok(digest)
}

/// Copies `expected` bytes. The input can have more, up to `limit`.
fn copy_exact(
    input: &mut impl Read,
    output: &mut impl Write,
    expected: u64,
    limit: u64,
    progress: &StreamProgress<'_>,
) -> Result<[u8; 32]> {
    let mut hasher = Sha256::new();
    let mut buffer = [0; STREAM_BUFFER];
    let mut done = 0_u64;
    progress.output(0)?;
    loop {
        let read = input.read(&mut buffer)?;
        if read == 0 {
            break;
        }
        let useful = expected.saturating_sub(done).min(read as u64);
        done = done.checked_add(read as u64).ok_or(PackageError::Limit)?;
        if done > limit {
            return Err(PackageError::Invalid("decoded base size"));
        }
        let useful = &buffer[..useful as usize];
        output.write_all(useful)?;
        hasher.update(useful);
        progress.output(done.min(expected))?;
    }
    if done < expected {
        return Err(PackageError::Invalid("decoded base size"));
    }
    Ok(hasher.finalize().into())
}

fn is_cancelled(error: &std::io::Error) -> bool {
    error
        .get_ref()
        .is_some_and(|source| source.downcast_ref::<CancelledIo>().is_some())
}

fn map_cancelled(error: PackageError) -> PackageError {
    match error {
        PackageError::Io(error) if is_cancelled(&error) => PackageError::Cancelled,
        other => other,
    }
}

fn map_io(error: std::io::Error) -> PackageError {
    if is_cancelled(&error) {
        PackageError::Cancelled
    } else {
        PackageError::Io(error)
    }
}

fn derive_mask(seed: &[u8; 16]) -> [u8; 16] {
    let mut keys = [0_u8; 16 * ROUND_KEYS];
    for (index, value) in seed.iter().copied().enumerate() {
        keys[index] = if value == 0 { index as u8 } else { value };
    }
    let mut round_constant = 1_u8;
    for round in 1..ROUND_KEYS {
        let previous = (round - 1) * 16;
        let current = round * 16;
        let transformed = [
            SUBSTITUTION[keys[previous + 13] as usize] ^ round_constant,
            SUBSTITUTION[keys[previous + 14] as usize],
            SUBSTITUTION[keys[previous + 15] as usize],
            SUBSTITUTION[keys[previous + 12] as usize],
        ];
        for index in 0..4 {
            keys[current + index] = keys[previous + index] ^ transformed[index];
        }
        for index in 4..16 {
            keys[current + index] = keys[previous + index] ^ keys[current + index - 4];
        }
        round_constant = if round_constant & 0x80 == 0 {
            round_constant << 1
        } else {
            (round_constant << 1) ^ 0x1b
        };
    }
    let mut mask = [0_u8; 16];
    for round in keys.as_chunks::<16>().0 {
        for (value, key) in mask.iter_mut().zip(round) {
            *value ^= key;
        }
    }
    mask
}

#[cfg(test)]
mod tests {
    use super::derive_mask;

    #[test]
    fn independent_seed_vector_produces_the_observed_xor_mask() {
        let seed = [
            0xd0, 0xd7, 0x01, 0x00, 0x00, 0x00, 0x00, 0x00, 0xc0, 0x9b, 0x00, 0x00, 0xfb, 0x4d,
            0x5f, 0x66,
        ];
        assert_eq!(
            derive_mask(&seed),
            [
                0x24, 0xe1, 0x74, 0xbd, 0x99, 0x4c, 0x36, 0x7b, 0x25, 0x6f, 0x14, 0x88, 0xf0, 0xa4,
                0x17, 0x1b,
            ]
        );
    }
}
