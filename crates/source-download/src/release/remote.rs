//! Reads a file of a release, also only some parts of it. When the connection is lost, it goes on
//! from the same byte.

use sha2::{Digest, Sha256};
use std::fs::{File, OpenOptions};
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::path::Path;
use std::time::Duration;

use super::{ReleaseError, ReleaseFile, Releases};

/// How many times in a row it can fail before giving up.
const ATTEMPTS: u32 = 6;
/// Going forward this little is quicker than asking again.
const SHORT_JUMP: u64 = 512 * 1024;
/// A ZIP has its list of files at the end, which is read in small parts.
const END: u64 = 256 * 1024;

pub struct RemoteFile<'a> {
    source: &'a dyn Releases,
    file: &'a ReleaseFile,
    position: u64,
    /// The open download, and the byte that comes next.
    stream: Option<(Box<dyn Read>, u64)>,
    /// The last bytes of the file.
    end: Vec<u8>,
    /// It is multiplied by two after each failure. The tests do not wait.
    pause: Duration,
    received: &'a dyn Fn(u64),
}

impl<'a> RemoteFile<'a> {
    /// `received` gets the size of each part that is read.
    pub fn new(
        source: &'a dyn Releases,
        file: &'a ReleaseFile,
        pause: Duration,
        received: &'a dyn Fn(u64),
    ) -> Self {
        Self {
            source,
            file,
            position: 0,
            stream: None,
            end: Vec::new(),
            pause,
            received,
        }
    }

    /// Keeps the last bytes in memory.
    pub fn load_end(&mut self) -> Result<(), ReleaseError> {
        self.load_from(self.file.size.saturating_sub(END))
    }

    /// The same, but from the byte `start`.
    pub fn load_from(&mut self, start: u64) -> Result<(), ReleaseError> {
        if start >= self.end_start() {
            return Ok(());
        }
        let mut end = Vec::new();
        let mut part = Self::new(self.source, self.file, self.pause, &|_| ());
        part.position = start;
        part.take(self.file.size - start).read_to_end(&mut end)?;
        self.end = end;
        Ok(())
    }

    /// The bytes that are in memory.
    #[must_use]
    pub fn end(&self) -> &[u8] {
        &self.end
    }

    fn end_start(&self) -> u64 {
        self.file.size - self.end.len() as u64
    }

    /// Gives the next bytes. Fails when the connection is lost.
    fn receive(&mut self, buffer: &mut [u8]) -> Result<usize, ReleaseError> {
        let is_near = |next: u64| (next..=next + SHORT_JUMP).contains(&self.position);
        let (mut stream, next) = match self.stream.take().filter(|(_, next)| is_near(*next)) {
            Some(open) => open,
            None => (self.source.open(self.file, self.position)?, self.position),
        };
        let lost = |error: io::Error| ReleaseError::Unreachable(error.to_string());
        let gap = self.position - next;
        if io::copy(&mut (&mut stream).take(gap), &mut io::sink()).map_err(lost)? < gap {
            return Err(cut());
        }
        let count = stream.read(buffer).map_err(lost)?;
        if count == 0 {
            return Err(cut());
        }
        self.stream = Some((stream, self.position + count as u64));
        Ok(count)
    }
}

fn cut() -> ReleaseError {
    ReleaseError::Unreachable("the connection was closed".into())
}

/// Whether asking again could work.
fn is_temporary(error: &ReleaseError) -> bool {
    match error {
        ReleaseError::Unreachable(_) => true,
        ReleaseError::Status(status) => *status == 408 || *status == 429 || *status >= 500,
        _ => false,
    }
}

impl Read for RemoteFile<'_> {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        if self.position >= self.file.size || buffer.is_empty() {
            return Ok(0);
        }
        let end_start = self.end_start();
        if let Some(offset) = self.position.checked_sub(end_start) {
            let count = (&self.end[offset as usize..]).read(buffer)?;
            self.position += count as u64;
            (self.received)(count as u64);
            return Ok(count);
        }
        let left = usize::try_from(end_start - self.position).unwrap_or(usize::MAX);
        let length = buffer.len().min(left);
        let mut pause = self.pause;
        let mut attempt = 1;
        loop {
            match self.receive(&mut buffer[..length]) {
                Ok(count) => {
                    self.position += count as u64;
                    (self.received)(count as u64);
                    return Ok(count);
                }
                Err(error) if attempt < ATTEMPTS && is_temporary(&error) => {
                    std::thread::sleep(pause);
                    pause *= 2;
                    attempt += 1;
                }
                Err(error) => return Err(io::Error::other(error)),
            }
        }
    }
}

impl Seek for RemoteFile<'_> {
    fn seek(&mut self, place: SeekFrom) -> io::Result<u64> {
        let position = match place {
            SeekFrom::Start(position) => Some(position),
            SeekFrom::Current(change) => self.position.checked_add_signed(change),
            SeekFrom::End(change) => self.file.size.checked_add_signed(change),
        };
        self.position = position.ok_or(io::ErrorKind::InvalidInput)?;
        Ok(self.position)
    }
}

/// What a power cut can leave without writing, at the end of a file.
const UNSURE: u64 = 16 * 1024 * 1024;

/// Downloads a whole file to `output`. If it is there from another time, only the rest is
/// downloaded. `received` gets the size of each part, also of the one that was there.
pub fn save_file(
    source: &dyn Releases,
    file: &ReleaseFile,
    output: &Path,
    pause: Duration,
    received: &dyn Fn(u64),
) -> Result<(), ReleaseError> {
    let mut saved = OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(output)?;
    let length = saved.metadata()?.len();
    if length > file.size {
        saved.set_len(0)?;
    } else if file.sha256.is_none() {
        // Nothing would say that its end is not right.
        saved.set_len(length.saturating_sub(UNSURE))?;
    }
    let mut digest = Sha256::new();
    let done = copy(&mut saved, &mut digest, &mut io::sink(), received)?;
    let mut remote = RemoteFile::new(source, file, pause, received);
    remote.seek(SeekFrom::Start(done))?;
    let total = done + copy(&mut remote, &mut digest, &mut saved, &|_| ())?;
    saved.sync_all()?;
    let digest = format!("{:x}", digest.finalize());
    if total != file.size || file.sha256.as_ref().is_some_and(|good| *good != digest) {
        discard(saved, output)?;
        return Err(ReleaseError::Damaged);
    }
    Ok(())
}

/// The next time, it starts from the beginning.
fn discard(file: File, path: &Path) -> io::Result<()> {
    drop(file);
    std::fs::remove_file(path)
}

fn copy(
    input: &mut dyn Read,
    digest: &mut Sha256,
    output: &mut dyn Write,
    received: &dyn Fn(u64),
) -> Result<u64, ReleaseError> {
    let mut buffer = vec![0; 256 * 1024];
    let mut total = 0;
    loop {
        let count = input.read(&mut buffer)?;
        if count == 0 {
            return Ok(total);
        }
        digest.update(&buffer[..count]);
        output.write_all(&buffer[..count])?;
        received(count as u64);
        total += count as u64;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Release;
    use std::cell::{Cell, RefCell};
    use std::fs;

    /// A server that closes the connection after some bytes.
    struct Unstable {
        contents: Vec<u8>,
        bytes_each_time: usize,
        /// The first byte of each question.
        asked: RefCell<Vec<u64>>,
        /// How many questions fail before the first answer.
        failures: Cell<u32>,
    }

    impl Unstable {
        fn new(contents: &[u8], bytes_each_time: usize) -> Self {
            Self {
                contents: contents.to_vec(),
                bytes_each_time,
                asked: RefCell::default(),
                failures: Cell::new(0),
            }
        }

        fn file(&self) -> ReleaseFile {
            ReleaseFile {
                name: "Voices.pak".into(),
                label: None,
                size: self.contents.len() as u64,
                sha256: Some(format!("{:x}", Sha256::digest(&self.contents))),
                url: String::new(),
            }
        }

        fn save(&self, output: &Path) -> Result<u64, ReleaseError> {
            let received = Cell::new(0);
            let count = |bytes| received.set(received.get() + bytes);
            save_file(self, &self.file(), output, Duration::ZERO, &count)?;
            Ok(received.get())
        }
    }

    impl Releases for Unstable {
        fn last(&self, _: &str) -> Result<Release, ReleaseError> {
            Err(ReleaseError::NoVersion)
        }

        fn open(&self, _: &ReleaseFile, start: u64) -> Result<Box<dyn Read>, ReleaseError> {
            self.asked.borrow_mut().push(start);
            if self.failures.get() > 0 {
                self.failures.set(self.failures.get() - 1);
                return Err(ReleaseError::Status(503));
            }
            let rest = self.contents[start as usize..].to_vec();
            Ok(Box::new(
                io::Cursor::new(rest).take(self.bytes_each_time as u64),
            ))
        }
    }

    #[test]
    fn a_lost_connection_goes_on_from_the_same_byte() {
        let server = Unstable::new(b"0123456789", 4);
        let temp = tempfile::tempdir().unwrap();
        let output = temp.path().join("Voices.pak");
        assert_eq!(server.save(&output).unwrap(), 10);
        assert_eq!(fs::read(&output).unwrap(), b"0123456789");
        assert_eq!(*server.asked.borrow(), [0, 4, 8]);
    }

    #[test]
    fn what_was_downloaded_another_day_is_used() {
        let server = Unstable::new(b"0123456789", 100);
        let temp = tempfile::tempdir().unwrap();
        let output = temp.path().join("Voices.pak");
        fs::write(&output, b"012345").unwrap();
        assert_eq!(server.save(&output).unwrap(), 10);
        assert_eq!(*server.asked.borrow(), [6]);
        // It is complete, so nothing is asked.
        assert_eq!(server.save(&output).unwrap(), 10);
        assert_eq!(server.asked.borrow().len(), 1);
    }

    #[test]
    fn the_end_of_a_file_without_a_digest_is_downloaded_again() {
        let server = Unstable::new(b"0123456789", 100);
        let file = ReleaseFile {
            sha256: None,
            ..server.file()
        };
        let temp = tempfile::tempdir().unwrap();
        let output = temp.path().join("Voices.pak");
        // The computer was turned off while it was being written.
        fs::write(&output, b"0123\0\0").unwrap();
        save_file(&server, &file, &output, Duration::ZERO, &|_| ()).unwrap();
        assert_eq!(fs::read(&output).unwrap(), b"0123456789");
    }

    #[test]
    fn a_different_file_is_not_accepted_and_starts_again() {
        let server = Unstable::new(b"0123456789", 100);
        let temp = tempfile::tempdir().unwrap();
        let output = temp.path().join("Voices.pak");
        for wrong in [&b"other"[..], b"a longer file than it should be"] {
            fs::write(&output, wrong).unwrap();
            if wrong.len() < 10 {
                assert!(matches!(server.save(&output), Err(ReleaseError::Damaged)));
                assert!(!output.exists());
            }
            assert!(server.save(&output).is_ok());
        }
    }

    #[test]
    fn it_gives_up_when_the_server_never_answers() {
        let server = Unstable::new(b"0123456789", 100);
        let temp = tempfile::tempdir().unwrap();
        let output = temp.path().join("Voices.pak");
        server.failures.set(ATTEMPTS - 1);
        assert!(server.save(&output).is_ok());
        fs::remove_file(&output).unwrap();
        server.failures.set(ATTEMPTS);
        assert!(matches!(
            server.save(&output),
            Err(ReleaseError::Status(503))
        ));
    }

    #[test]
    fn only_the_parts_that_are_read_are_downloaded() {
        let contents: Vec<u8> = (0..4_000_000_u32).map(|number| number as u8).collect();
        let server = Unstable::new(&contents, usize::MAX);
        let file = server.file();
        let received = Cell::new(0);
        let count = |bytes| received.set(received.get() + bytes);
        let mut remote = RemoteFile::new(&server, &file, Duration::ZERO, &count);
        remote.load_end().unwrap();
        let mut read = |place: u64| {
            let mut bytes = [0; 10];
            remote.seek(SeekFrom::Start(place)).unwrap();
            remote.read_exact(&mut bytes).unwrap();
            assert_eq!(bytes, contents[place as usize..][..10], "{place}");
        };
        // The end is in memory, and a short jump does not ask again.
        read(3_999_000);
        read(1_000_000);
        read(1_000_100);
        read(100);
        let end = 4_000_000 - END;
        assert_eq!(*server.asked.borrow(), [end, 1_000_000, 100]);
        assert_eq!(received.get(), 40);
        // A part can be in both places.
        remote.seek(SeekFrom::Start(end - 5)).unwrap();
        let mut bytes = [0; 10];
        remote.read_exact(&mut bytes).unwrap();
        assert_eq!(bytes, contents[end as usize - 5..][..10]);
    }
}
