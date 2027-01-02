//! Downloads a file of the last release of a repository.

use moogle_source_download::{GitHub, Release, ReleaseFile, Releases as _, save_file};
use std::cell::Cell;
use std::path::Path;
use std::time::Duration;

/// The first wait after losing the connection.
const PAUSE: Duration = Duration::from_secs(1);

pub(crate) fn last_release(repository: &str) -> Result<Release, String> {
    GitHub::default()
        .last(repository)
        .map_err(|error| error.to_string())
}

/// `progress` gets the bytes so far and the total.
pub(crate) fn download(
    file: &ReleaseFile,
    output: &Path,
    progress: &dyn Fn(u64, u64),
) -> Result<(), String> {
    let done = Cell::new(0);
    let received = |bytes| {
        done.set(file.size.min(done.get() + bytes));
        progress(done.get(), file.size);
    };
    save_file(&GitHub::default(), file, output, PAUSE, &received).map_err(|error| error.to_string())
}

/// The browsers do the same, so Windows checks the program the first time that it opens. Some
/// disks cannot save the mark.
pub(crate) fn mark_as_downloaded(program: &Path, url: &str) {
    #[cfg(windows)]
    {
        let mut mark = program.as_os_str().to_owned();
        mark.push(":Zone.Identifier");
        let text = format!("[ZoneTransfer]\r\nZoneId=3\r\nHostUrl={url}\r\n");
        let _ = std::fs::write(mark, text);
    }
    #[cfg(not(windows))]
    let _ = (program, url);
}

#[cfg(test)]
mod tests {
    #[cfg(windows)]
    #[test]
    fn windows_sees_that_a_program_was_downloaded() {
        let temp = tempfile::tempdir().unwrap();
        let program = temp.path().join("Tool.exe");
        std::fs::write(&program, "program").unwrap();
        super::mark_as_downloaded(&program, "https://github.com/a/b");
        let mark = temp.path().join("Tool.exe:Zone.Identifier");
        let mark = std::fs::read_to_string(mark).unwrap();
        assert!(mark.contains("ZoneId=3\r\n"));
        assert_eq!(std::fs::read(&program).unwrap(), b"program");
        assert_eq!(std::fs::read_dir(temp.path()).unwrap().count(), 1);
    }
}
