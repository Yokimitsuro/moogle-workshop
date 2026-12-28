use std::fs::File;
use std::io::{Read, Result, Seek, SeekFrom};
use std::sync::Arc;

const BUFFER: usize = 32 * 1024;

/// An independent buffered cursor over an open package. Clones share the file
/// handle, so several threads can stream content without opening the package or
/// parsing its directory again.
#[derive(Debug)]
pub(crate) struct PackageReader {
    file: Arc<File>,
    /// Offset in the file right after the buffered bytes.
    position: u64,
    buffer: Vec<u8>,
    consumed: usize,
}

impl Clone for PackageReader {
    fn clone(&self) -> Self {
        Self {
            file: Arc::clone(&self.file),
            position: self.logical_position(),
            buffer: Vec::new(),
            consumed: 0,
        }
    }
}

impl PackageReader {
    pub(crate) fn new(file: File) -> Self {
        Self {
            file: Arc::new(file),
            position: 0,
            buffer: Vec::new(),
            consumed: 0,
        }
    }

    fn logical_position(&self) -> u64 {
        self.position - (self.buffer.len() - self.consumed) as u64
    }

    #[cfg(windows)]
    fn read_at(&self, output: &mut [u8], offset: u64) -> Result<usize> {
        std::os::windows::fs::FileExt::seek_read(&*self.file, output, offset)
    }

    #[cfg(unix)]
    fn read_at(&self, output: &mut [u8], offset: u64) -> Result<usize> {
        std::os::unix::fs::FileExt::read_at(&*self.file, output, offset)
    }
}

impl Read for PackageReader {
    fn read(&mut self, output: &mut [u8]) -> Result<usize> {
        if self.consumed == self.buffer.len() {
            if output.len() >= BUFFER {
                let count = self.read_at(output, self.position)?;
                self.position += count as u64;
                return Ok(count);
            }
            let mut buffer = std::mem::take(&mut self.buffer);
            self.consumed = 0;
            buffer.resize(BUFFER, 0);
            let count = self.read_at(&mut buffer, self.position)?;
            buffer.truncate(count);
            self.position += count as u64;
            self.buffer = buffer;
        }
        let available = &self.buffer[self.consumed..];
        let count = available.len().min(output.len());
        output[..count].copy_from_slice(&available[..count]);
        self.consumed += count;
        Ok(count)
    }
}

impl Seek for PackageReader {
    fn seek(&mut self, target: SeekFrom) -> Result<u64> {
        let (base, delta) = match target {
            SeekFrom::Start(offset) => (offset, 0),
            SeekFrom::Current(delta) => (self.logical_position(), delta),
            SeekFrom::End(delta) => (self.file.metadata()?.len(), delta),
        };
        let offset = base.checked_add_signed(delta).ok_or_else(|| {
            std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                "seek before the start of the package",
            )
        })?;
        let buffered_from = self.position - self.buffer.len() as u64;
        if (buffered_from..=self.position).contains(&offset) {
            // The difference is at most the buffer length.
            self.consumed = (offset - buffered_from) as usize;
        } else {
            self.buffer.clear();
            self.consumed = 0;
            self.position = offset;
        }
        Ok(offset)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    #[test]
    fn clones_read_the_same_bytes_as_the_file_from_any_position() {
        let bytes = (0..200_000_u32)
            .map(|i| (i % 251) as u8)
            .collect::<Vec<_>>();
        let mut file = tempfile::tempfile().unwrap();
        file.write_all(&bytes).unwrap();
        let mut reader = PackageReader::new(file);
        let mut output = [0; 100];
        // Small, repeated, backward and end-relative seeks around the buffer.
        for start in [0, 50, 10, 32_700, 32_768, 90_000, 89_990, 199_950, 200_000] {
            assert_eq!(reader.seek(SeekFrom::Start(start)).unwrap(), start);
            let expected = &bytes[start as usize..bytes.len().min(start as usize + 100)];
            let mut read = 0;
            while read < expected.len() {
                read += reader.read(&mut output[read..expected.len()]).unwrap();
            }
            assert_eq!(&output[..read], expected);
            assert_eq!(reader.stream_position().unwrap(), start + read as u64);
        }
        assert_eq!(reader.read(&mut output).unwrap(), 0);
        reader.seek(SeekFrom::End(-7)).unwrap();
        let mut clone = reader.clone();
        reader.seek(SeekFrom::Start(3)).unwrap();
        let mut tail = Vec::new();
        clone.read_to_end(&mut tail).unwrap();
        assert_eq!(tail, bytes[bytes.len() - 7..]);
        let mut rest = Vec::new();
        reader.read_to_end(&mut rest).unwrap();
        assert_eq!(rest, bytes[3..]);
        assert!(reader.seek(SeekFrom::Current(-300_000)).is_err());
    }
}
