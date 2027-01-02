//! Downloads from a server that is not always well.

use sha2::{Digest, Sha256};
use std::cell::Cell;
use std::fs;
use std::io::{self, Read, Seek, SeekFrom};
use std::ops::Range;
use std::path::Path;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Duration;

use super::ahead::{BLOCK, blocks_soon};
use super::remote::{ATTEMPTS, END};
use super::*;

/// A server that closes the connection after some bytes.
struct Unstable {
    contents: Vec<u8>,
    bytes_each_time: usize,
    /// The first byte of each question.
    asked: Mutex<Vec<u64>>,
    /// How many questions fail before the first answer.
    failures: AtomicU32,
    /// It does not answer when somebody asks for a part that is not the last one.
    refuses_parts: bool,
}

impl Unstable {
    fn new(contents: &[u8], bytes_each_time: usize) -> Self {
        Self {
            contents: contents.to_vec(),
            bytes_each_time,
            asked: Mutex::default(),
            failures: AtomicU32::new(0),
            refuses_parts: false,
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

    fn open(&self, file: &ReleaseFile, part: Range<u64>) -> Result<Box<dyn Read>, ReleaseError> {
        self.asked.lock().unwrap().push(part.start);
        let failures = self.failures.load(Ordering::Relaxed);
        if failures > 0 {
            self.failures.store(failures - 1, Ordering::Relaxed);
            return Err(ReleaseError::Status(503));
        }
        if self.refuses_parts && part.end < file.size {
            return Err(ReleaseError::Status(429));
        }
        let rest = self.contents[part.start as usize..part.end as usize].to_vec();
        Ok(Box::new(
            io::Cursor::new(rest).take(self.bytes_each_time as u64),
        ))
    }
}

/// No two places near each other are the same.
fn large(size: u32) -> Vec<u8> {
    (0..size)
        .map(|number| (number ^ number >> 8 ^ number >> 16) as u8)
        .collect()
}

#[test]
fn a_lost_connection_goes_on_from_the_same_byte() {
    let server = Unstable::new(b"0123456789", 4);
    let temp = tempfile::tempdir().unwrap();
    let output = temp.path().join("Voices.pak");
    assert_eq!(server.save(&output).unwrap(), 10);
    assert_eq!(fs::read(&output).unwrap(), b"0123456789");
    assert_eq!(*server.asked.lock().unwrap(), [0, 4, 8]);
}

#[test]
fn what_was_downloaded_another_day_is_used() {
    let server = Unstable::new(b"0123456789", 100);
    let temp = tempfile::tempdir().unwrap();
    let output = temp.path().join("Voices.pak");
    fs::write(&output, b"012345").unwrap();
    assert_eq!(server.save(&output).unwrap(), 10);
    assert_eq!(*server.asked.lock().unwrap(), [6]);
    // It is complete, so nothing is asked.
    assert_eq!(server.save(&output).unwrap(), 10);
    assert_eq!(server.asked.lock().unwrap().len(), 1);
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
    server.failures.store(ATTEMPTS - 1, Ordering::Relaxed);
    assert!(server.save(&output).is_ok());
    fs::remove_file(&output).unwrap();
    server.failures.store(ATTEMPTS, Ordering::Relaxed);
    assert!(matches!(
        server.save(&output),
        Err(ReleaseError::Status(503))
    ));
}

#[test]
fn only_the_parts_that_are_read_are_downloaded() {
    let contents = large(4_000_000);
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
    assert_eq!(*server.asked.lock().unwrap(), [end, 1_000_000, 100]);
    assert_eq!(received.get(), 40);
    // A part can be in both places.
    remote.seek(SeekFrom::Start(end - 5)).unwrap();
    let mut bytes = [0; 10];
    remote.read_exact(&mut bytes).unwrap();
    assert_eq!(bytes, contents[end as usize - 5..][..10]);
}

#[test]
fn a_large_file_comes_in_several_blocks() {
    let contents = large(5 * BLOCK as u32 + 12_345);
    let server = Unstable::new(&contents, 1_500_000);
    let temp = tempfile::tempdir().unwrap();
    let output = temp.path().join("Voices.pak");
    fs::write(&output, &contents[..1_000]).unwrap();
    assert_eq!(server.save(&output).unwrap(), contents.len() as u64);
    assert!(fs::read(&output).unwrap() == contents);
    // Each block goes on from its own byte when its connection is lost.
    let mut asked = server.asked.lock().unwrap().clone();
    asked.sort_unstable();
    let blocks = (1_000..contents.len() as u64).step_by(BLOCK as usize);
    let expected: Vec<_> = blocks
        .flat_map(|start| {
            let end = contents.len().min((start + BLOCK) as usize) as u64;
            (start..end).step_by(1_500_000)
        })
        .collect();
    assert_eq!(asked, expected);
}

#[test]
fn a_fast_line_asks_for_more_blocks() {
    let in_ten_seconds = |megabytes: u64| blocks_soon(megabytes << 20, Duration::from_secs(10));
    assert_eq!(in_ten_seconds(0), 2);
    assert_eq!(in_ten_seconds(20), 2);
    assert_eq!(in_ten_seconds(200), 7);
    assert_eq!(in_ten_seconds(1_000), 16);
    assert_eq!(blocks_soon(1 << 20, Duration::ZERO), 16);
}

#[test]
fn a_server_that_refuses_the_blocks_is_asked_for_everything() {
    let mut server = Unstable::new(&large(3 * BLOCK as u32), usize::MAX);
    server.refuses_parts = true;
    let temp = tempfile::tempdir().unwrap();
    let output = temp.path().join("Voices.pak");
    assert!(server.save(&output).is_ok());
    assert!(fs::read(&output).unwrap() == server.contents);
}

#[test]
fn a_large_download_that_cannot_go_on_ends() {
    let server = Unstable::new(&large(4 * BLOCK as u32), usize::MAX);
    let temp = tempfile::tempdir().unwrap();
    let output = temp.path().join("Voices.pak");
    server.failures.store(u32::MAX, Ordering::Relaxed);
    assert!(matches!(
        server.save(&output),
        Err(ReleaseError::Status(503))
    ));
    server.failures.store(0, Ordering::Relaxed);
    assert!(server.save(&output).is_ok());
}

#[test]
fn what_is_between_the_parts_is_not_downloaded() {
    let contents = large(6 * BLOCK as u32);
    let server = Unstable::new(&contents, usize::MAX);
    let file = server.file();
    let received = Cell::new(0);
    let count = |bytes| received.set(received.get() + bytes);
    let last = 5 * BLOCK;
    std::thread::scope(|scope| {
        let mut remote = RemoteFile::new(&server, &file, Duration::ZERO, &count);
        // The first two are near, so they come together.
        remote.download_ahead(scope, [10..1_000, 900..5_000, last..last + 2_000]);
        let mut read = |place: u64| {
            let mut bytes = [0; 300];
            remote.seek(SeekFrom::Start(place)).unwrap();
            remote.read_exact(&mut bytes).unwrap();
            assert_eq!(bytes, contents[place as usize..][..300], "{place}");
        };
        read(10);
        read(4_700);
        read(last);
        read(last + 1_000);
        assert_eq!(received.get(), 4_990 + 2_000);
        let mut asked = server.asked.lock().unwrap().clone();
        asked.sort_unstable();
        assert_eq!(asked, [10, last]);
        // The rest can still be read.
        read(2 * BLOCK);
        read(50);
        assert_eq!(server.asked.lock().unwrap().len(), 4);
    });
}
