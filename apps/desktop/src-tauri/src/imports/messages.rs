use moogle_library::PackageRecord;
use moogle_repository_import::DetachedRepository;
use serde::{Deserialize, Serialize};
use std::io::{self, Write};
use std::path::PathBuf;

use crate::tools::PreparedTool;

pub(super) const MAX_MESSAGE: u64 = 32 * 1024 * 1024;

/// A mod of the library that came from a repository.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct InstalledMod {
    pub(super) id: String,
    pub(super) package: PathBuf,
    /// The identifiers of its options, on or off.
    pub(super) options: Vec<String>,
}

#[derive(Serialize, Deserialize)]
pub(crate) enum Request {
    Inspect {
        url: String,
        directory: PathBuf,
    },
    InspectArchive {
        path: PathBuf,
        directory: PathBuf,
    },
    InspectArchiveUrl {
        url: String,
        directory: PathBuf,
    },
    InspectPak {
        path: PathBuf,
    },
    ImportPak {
        path: PathBuf,
        expected_sha256: String,
        directory: PathBuf,
        game: String,
    },
    Import {
        repository: DetachedRepository,
        directory: PathBuf,
        game: Option<String>,
        kind: String,
        installed: Vec<InstalledMod>,
    },
    /// The last version of a repository that is already a mod.
    Update {
        url: String,
        directory: PathBuf,
        game: String,
        installed: Vec<InstalledMod>,
    },
    Download {
        url: String,
        directory: PathBuf,
        game: Option<String>,
    },
    ImportLocal {
        path: PathBuf,
        directory: PathBuf,
    },
    Lua {
        repository: DetachedRepository,
    },
    /// The last version of a program to make mods.
    Tool {
        repository: String,
        directory: PathBuf,
    },
    /// The last installer of a game that is not in the stores.
    PortSetup {
        product_id: String,
        directory: PathBuf,
    },
}

#[derive(Serialize, Deserialize)]
pub(crate) enum Output {
    Review(Box<DetachedRepository>),
    PakReview(crate::imports::unreal_pak::PakSourceReview),
    Artifact(Artifact),
    Artifacts(Vec<Artifact>),
    Lua(Vec<LuaCheck>),
    Tool(PreparedTool),
    /// The name of the file.
    PortSetup(String),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LuaCheck {
    pub(super) target: String,
    pub(super) valid: bool,
    pub(super) error: Option<String>,
}

#[derive(Serialize, Deserialize)]
pub(crate) struct Artifact {
    pub(super) path: PathBuf,
    pub(super) kind: String,
    pub(super) sha256: String,
    pub(super) size: u64,
    pub(super) record: Option<PackageRecord>,
}

#[derive(Serialize, Deserialize)]
pub(super) enum Message {
    Progress {
        stage: String,
        completed: u64,
        total: Option<u64>,
    },
    Done(Box<Output>),
    Failed(String),
}

pub(super) fn write_message(message: &Message) -> io::Result<()> {
    let mut stdout = io::stdout().lock();
    serde_json::to_writer(&mut stdout, message)?;
    stdout.write_all(b"\n")?;
    stdout.flush()
}
