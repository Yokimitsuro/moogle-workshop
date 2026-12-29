//! Copies and reads files, and says how much is done.

use moogle_adapter_api::{AdapterError, BuildEvent, ContentProvider, Observer};
use moogle_domain::{AssetTarget, ContentRef, Digest, InstallPath, PatchAction, PatchOperation};
use moogle_transaction::portable_key;
use sha2::{Digest as _, Sha256};
use std::fs::{self, File};
use std::io::{ErrorKind, Read, Write};
use std::path::{Path, PathBuf};
use std::time::Duration;

use crate::error::{Error, Result};

/// Free space that must be left in a disk.
const SPACE_MARGIN: u64 = 64 * 1024 * 1024;
const RENAME_ATTEMPTS: u32 = 60;
const RENAME_PAUSE: Duration = Duration::from_millis(50);
#[cfg(windows)]
const REPARSE_POINT: u32 = 0x400;

/// Runs independent work on several threads. The observer gets how many items are done.
pub(crate) fn in_parallel<T: Sync, R: Send>(
    items: &[T],
    phase: &'static str,
    observer: &mut Observer<'_>,
    work: impl Fn(&T, &mut Observer<'_>) -> Result<R> + Sync,
) -> Result<Vec<R>> {
    let total = items.len() as u64;
    moogle_parallel::map(
        items,
        &mut |completed| {
            observer(BuildEvent {
                phase,
                completed: completed as u64,
                total,
            })
        },
        |item, stop| work(item, &mut |_| !stop.requested()),
    )
    .map_err(|failure| match failure {
        moogle_parallel::Failure::Task(error) => error,
        moogle_parallel::Failure::Cancelled => Error::Cancelled,
    })
}

/// The path and the content of a file that a mod puts in the game.
pub(crate) fn installed_file(operation: &PatchOperation) -> Result<(&str, &ContentRef)> {
    match (&operation.target, &operation.action) {
        (AssetTarget::Path(path), PatchAction::Add(content) | PatchAction::Replace(content)) => {
            Ok((path.as_str(), content))
        }
        (target, _) => Err(Error::Unsupported(format!("{target:?}"))),
    }
}

/// The same path for Windows, and a key that is equal for two names of the same file. Names
/// that Windows does not accept are an error.
pub(crate) fn install_path(path: &str) -> Result<(InstallPath, String)> {
    let path = InstallPath::new(path.split('/').collect::<PathBuf>())
        .map_err(|_| Error::Unsupported(path.to_owned()))?;
    let key = portable_key(&path)?;
    Ok((path, key))
}

/// The information of a real file or folder. A link is an error, because it could be anywhere.
pub(crate) fn node(path: &Path, is_folder: bool) -> Result<fs::Metadata> {
    let metadata = fs::symlink_metadata(path)?;
    #[cfg(windows)]
    let is_link = {
        use std::os::windows::fs::MetadataExt;
        metadata.file_attributes() & REPARSE_POINT != 0
    };
    #[cfg(not(windows))]
    let is_link = metadata.file_type().is_symlink();
    if is_link || metadata.is_dir() != is_folder || metadata.is_file() == is_folder {
        return Err(Error::Invalid(
            "a file or folder of the game is not regular",
        ));
    }
    Ok(metadata)
}

/// Whether there is a real folder there.
pub(crate) fn has_folder(path: &Path) -> Result<bool> {
    match node(path, true) {
        Ok(_) => Ok(true),
        Err(error) if is_missing(&error) => Ok(false),
        Err(error) => Err(error),
    }
}

pub(crate) fn is_missing(error: &Error) -> bool {
    matches!(error, Error::Io(error) if error.kind() == ErrorKind::NotFound)
}

/// Whether `content` bytes fit in the disk of a folder.
pub(crate) fn check_space(folder: &Path, content: u64) -> Result<()> {
    let required = content.saturating_add(SPACE_MARGIN);
    let available = fs2::available_space(folder)?;
    if required > available {
        return Err(Error::Space {
            required,
            available,
        });
    }
    Ok(())
}

fn go_on(observer: &mut Observer<'_>, completed: u64, total: u64) -> Result<()> {
    let event = BuildEvent {
        phase: "checking",
        completed,
        total,
    };
    observer(event).then_some(()).ok_or(Error::Cancelled)
}

pub(crate) fn hash(path: &Path, observer: &mut Observer<'_>) -> Result<Digest> {
    let mut file = File::open(path)?;
    let total = file.metadata()?.len();
    let mut completed = 0_u64;
    let mut digest = Sha256::new();
    let mut buffer = vec![0_u8; total.clamp(1, 256 * 1024) as usize];
    loop {
        go_on(observer, completed, total)?;
        let count = file.read(&mut buffer)?;
        if count == 0 {
            return Ok(Digest::new(digest.finalize().into()));
        }
        digest.update(&buffer[..count]);
        completed += count as u64;
    }
}

struct Checked<'a, 'b> {
    output: File,
    observer: &'a mut Observer<'b>,
    expected: u64,
    copied: u64,
    digest: Sha256,
}

impl Write for Checked<'_, '_> {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        let next = self.copied.saturating_add(bytes.len() as u64);
        if next > self.expected {
            return Err(std::io::Error::other("a file exceeds its declared size"));
        }
        go_on(self.observer, self.copied, self.expected).map_err(std::io::Error::other)?;
        self.output.write_all(bytes)?;
        self.digest.update(bytes);
        self.copied = next;
        Ok(bytes.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        self.output.flush()
    }
}

/// Writes a file of a mod to `output`, a new file, and checks its size and digest.
pub(crate) fn write_new(
    provider: &dyn ContentProvider,
    content: &ContentRef,
    output: &Path,
    observer: &mut Observer<'_>,
) -> Result<()> {
    let mut writer = Checked {
        output: File::create_new(output)?,
        observer,
        expected: content.size,
        copied: 0,
        digest: Sha256::new(),
    };
    let copied = provider.copy_to(content, &mut writer);
    // A cancellation arrives as an error of the copy.
    go_on(writer.observer, writer.copied, content.size)?;
    copied.map_err(|error| match error {
        AdapterError::Cancelled => Error::Cancelled,
        AdapterError::Io(error) => Error::Io(error),
        AdapterError::Other(reason) => Error::Io(std::io::Error::other(reason)),
    })?;
    let digest = Digest::new(writer.digest.finalize().into());
    if writer.copied != content.size || digest != content.digest {
        return Err(Error::Changed);
    }
    Ok(())
}

/// Windows does not rename a folder while an antivirus reads its new files, so it tries again.
pub(crate) fn rename(from: &Path, to: &Path) -> Result<()> {
    let mut attempts = 0;
    loop {
        match fs::rename(from, to) {
            Err(error)
                if error.kind() == ErrorKind::PermissionDenied && attempts < RENAME_ATTEMPTS =>
            {
                attempts += 1;
                std::thread::sleep(RENAME_PAUSE);
            }
            result => return Ok(result?),
        }
    }
}
