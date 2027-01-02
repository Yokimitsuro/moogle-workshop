//! Reads a file of a release, also only some parts of it. When the connection is lost, it goes on
//! from the same byte.

use std::io::{self, Read, Seek, SeekFrom};
use std::ops::Range;
use std::thread::Scope;
use std::time::Duration;

use super::ahead::{Ahead, BLOCK};
use super::{ReleaseError, ReleaseFile, Releases};

/// How many times in a row it can fail before giving up.
pub(super) const ATTEMPTS: u32 = 6;
/// Going forward this little is quicker than asking again.
const SHORT_JUMP: u64 = 512 * 1024;
/// A ZIP has its list of files at the end, which is read in small parts.
pub(super) const END: u64 = 256 * 1024;

pub struct RemoteFile<'a> {
    source: &'a dyn Releases,
    file: &'a ReleaseFile,
    position: u64,
    /// Where the part that is read ends.
    until: u64,
    /// The open download, and the byte that comes next.
    stream: Option<(Box<dyn Read>, u64)>,
    /// The last bytes of the file.
    end: Vec<u8>,
    /// The parts that come with several connections.
    ahead: Option<Ahead>,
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
            until: file.size,
            stream: None,
            end: Vec::new(),
            ahead: None,
            pause,
            received,
        }
    }

    /// Only one part of the file.
    pub(super) fn part(
        source: &'a dyn Releases,
        file: &'a ReleaseFile,
        pause: Duration,
        part: Range<u64>,
    ) -> Self {
        let mut remote = Self::new(source, file, pause, &|_| ());
        remote.position = part.start;
        remote.until = part.end;
        remote
    }

    /// Starts to download these parts, which must be in order, with several connections. The
    /// other ones are still downloaded when they are read.
    pub fn download_ahead<'scope>(
        &mut self,
        scope: &'scope Scope<'scope, '_>,
        parts: impl IntoIterator<Item = Range<u64>>,
    ) where
        'a: 'scope,
    {
        let mut together: Vec<Range<u64>> = Vec::new();
        for part in parts {
            let end = part.end.min(self.end_start());
            match together.last_mut() {
                Some(last) if part.start <= last.end + SHORT_JUMP => last.end = last.end.max(end),
                _ if part.start < end => together.push(part.start..end),
                _ => {}
            }
        }
        let starts = together.into_iter().flat_map(|part| {
            let starts = (part.start..part.end).step_by(BLOCK as usize);
            starts.map(move |start| start..part.end.min(start + BLOCK))
        });
        let blocks: Vec<_> = starts.collect();
        // With only one there is nothing to share out.
        self.ahead = (blocks.len() > 1)
            .then(|| Ahead::start(scope, self.source, self.file, self.pause, blocks));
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
        let part = start..self.file.size;
        Self::part(self.source, self.file, self.pause, part).read_to_end(&mut end)?;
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
            None => {
                let part = self.position..self.until;
                (self.source.open(self.file, part)?, self.position)
            }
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

pub(super) fn cut() -> ReleaseError {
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
        if self.position >= self.until || buffer.is_empty() {
            return Ok(0);
        }
        let end_start = self.end_start();
        if let Some(offset) = self.position.checked_sub(end_start) {
            let count = (&self.end[offset as usize..]).read(buffer)?;
            self.position += count as u64;
            (self.received)(count as u64);
            return Ok(count);
        }
        let left = end_start.min(self.until) - self.position;
        let length = buffer
            .len()
            .min(usize::try_from(left).unwrap_or(usize::MAX));
        if let Some(ahead) = self.ahead.as_mut().filter(|ahead| ahead.has(self.position)) {
            match ahead.read(self.position, &mut buffer[..length], self.received) {
                Ok(count) => {
                    self.position += count as u64;
                    return Ok(count);
                }
                // It can be because of so many connections. It goes on with only one.
                Err(ReleaseError::Status(_)) => self.ahead = None,
                Err(error) => return Err(io::Error::other(error)),
            }
        }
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
