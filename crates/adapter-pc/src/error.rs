//! Everything that can go wrong with a PC game.

use moogle_adapter_api::Failure;
use moogle_transaction::InstallError;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum Error {
    #[error("Installing mods for this game is not supported yet.")]
    UnknownGame,
    #[error("PC HD adapter I/O: {0}")]
    Io(#[from] std::io::Error),
    #[error(transparent)]
    Format(#[from] moogle_formats_pc_package::PackageError),
    #[error(transparent)]
    Archive(#[from] moogle_formats_bar::BarError),
    #[error(transparent)]
    BbsArc(#[from] moogle_formats_bbs_arc::ArcError),
    #[error(transparent)]
    ArdResource(#[from] moogle_formats_kh1_ard::ArdResourceError),
    #[error(transparent)]
    ListPatch(#[from] moogle_formats_kh2_list::ListPatchError),
    #[error(transparent)]
    MessagePatch(#[from] moogle_formats_kh2_message::MessagePatchError),
    #[error("message patch '{path}' failed: {source}")]
    MessagePatchAt {
        path: String,
        source: moogle_formats_kh2_message::MessagePatchError,
    },
    #[error(transparent)]
    SpawnPoint(#[from] moogle_formats_kh2_spawnpoint::SpawnPointError),
    #[error("spawnpoint '{path}' failed: {source}")]
    SpawnPointAt {
        path: String,
        source: moogle_formats_kh2_spawnpoint::SpawnPointError,
    },
    #[error(transparent)]
    AreaDataScript(#[from] moogle_formats_kh2_areascript::AreaScriptError),
    #[error(transparent)]
    Image(#[from] moogle_formats_kh2_image::ImageError),
    #[error(transparent)]
    Content(#[from] moogle_adapter_api::AdapterError),
    #[error(transparent)]
    Install(#[from] InstallError),
    #[error("PC HD adapter: {0}")]
    Invalid(&'static str),
    #[error("game executable validation failed: {0}")]
    Executable(String),
    #[error("Lua runtime: {0}")]
    Runtime(String),
    #[error("game installation or staged content changed")]
    Changed,
    #[error(
        "PC HD target not supported: {0}. Only complete existing base assets and existing remastered sections can be replaced; scripts and native binaries are not applied."
    )]
    Unsupported(String),
    #[error("PC HD target is missing or ambiguous: {0}")]
    Missing(String),
    #[error("PC HD staging cancelled")]
    Cancelled,
    #[error("not enough staging space: need {required} bytes; available {available}")]
    Space { required: u64, available: u64 },
}

pub(crate) type Result<T> = std::result::Result<T, Error>;

impl From<Failure<Error>> for Error {
    fn from(failure: Failure<Error>) -> Self {
        match failure {
            Failure::Task(error) => error,
            Failure::Cancelled => Self::Cancelled,
        }
    }
}
