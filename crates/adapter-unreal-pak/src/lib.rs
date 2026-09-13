//! Transactional installation of opaque Unreal Engine patch packages.

use fs2::available_space;
use moogle_adapter_api::{AdapterError, ContentProvider};
use moogle_domain::{
    AssetTarget, ContentRef, Digest, InstallPath, InstallationId, PatchAction, PatchPlan,
    TransactionId,
};
use moogle_installation_pc::validate_game_executable;
use moogle_transaction::{
    FileInstaller, InstallControl, InstallError, InstallEvent, StagedBuild, StagedChange,
};
use sha2::{Digest as _, Sha256};
use std::collections::BTreeSet;
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use tempfile::TempDir;
use thiserror::Error;

pub const BBS_02_GAME: &str = "kh-0.2-birth-by-sleep";
pub const KH3_GAME: &str = "kh3-remind";
pub const BBS_02_EDITION: &str = "pc-hd-2.8";
pub const KH3_EDITION: &str = "pc-kh3-remind";
pub const TARGET_PREFIX: &str = "unreal-pak/";
pub const MAX_PAK_BYTES: u64 = 16 * 1024 * 1024 * 1024;
const MAX_PAKS: usize = 4_096;
const STAGING_MARGIN: u64 = 16 * 1024 * 1024;

#[derive(Debug, Clone)]
pub struct BuildEvent {
    pub phase: &'static str,
    pub completed: u64,
    pub total: u64,
}

pub type Observer<'a> = dyn FnMut(BuildEvent) -> bool + 'a;

#[derive(Debug, Error)]
pub enum Error {
    #[error("Unreal PAK adapter I/O: {0}")]
    Io(#[from] std::io::Error),
    #[error(transparent)]
    Install(#[from] InstallError),
    #[error("game executable validation failed: {0}")]
    Executable(String),
    #[error("Unreal PAK target is not supported: {0}")]
    Unsupported(String),
    #[error("Unreal PAK installation is invalid: {0}")]
    Invalid(&'static str),
    #[error("Unreal PAK installation or staged content changed")]
    Changed,
    #[error("Unreal PAK staging cancelled")]
    Cancelled,
    #[error("not enough staging space: need {required} bytes; available {available}")]
    Space { required: u64, available: u64 },
}

type Result<T> = std::result::Result<T, Error>;

pub struct UnrealPakAdapter {
    game: &'static str,
    root: PathBuf,
    id: InstallationId,
    executable: PathBuf,
    executable_digest: Digest,
    paks_root: InstallPath,
    fingerprint: String,
}

pub struct PreparedUnrealPakBuild {
    _temporary: TempDir,
    root: PathBuf,
    plan: PatchPlan,
    build: StagedBuild,
    executable: PathBuf,
    executable_digest: Digest,
}

#[must_use]
pub fn edition_for_game(game: &str) -> Option<&'static str> {
    match game {
        BBS_02_GAME => Some(BBS_02_EDITION),
        KH3_GAME => Some(KH3_EDITION),
        _ => None,
    }
}

#[must_use]
pub fn product_for_game(game: &str) -> Option<&'static str> {
    match game {
        BBS_02_GAME => Some("kh-2.8"),
        KH3_GAME => Some("kh3"),
        _ => None,
    }
}

/// Returns whether a transaction path is one of this adapter's owned PAK files.
#[must_use]
pub fn is_managed_install_path(path: &str) -> bool {
    let path = path.replace('\\', "/").to_ascii_lowercase();
    let rest = [
        "kingdom hearts 0.2 birth by sleep/content/paks/~mods/",
        "kingdom hearts iii/content/paks/~mods/",
    ]
    .into_iter()
    .find_map(|prefix| path.strip_prefix(prefix));
    let Some(file) = rest else {
        return false;
    };
    !file.contains('/')
        && file.starts_with("moogle_")
        && file.ends_with("_p.pak")
        && file
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'-' | b'.'))
}

fn paks_root_for_game(game: &str) -> Option<&'static str> {
    match game {
        BBS_02_GAME => Some("KINGDOM HEARTS 0.2 Birth by Sleep/Content/Paks"),
        KH3_GAME => Some("KINGDOM HEARTS III/Content/Paks"),
        _ => None,
    }
}

impl UnrealPakAdapter {
    /// Opens an allowlisted game root without creating or changing files.
    pub fn open(
        game: &str,
        root: &Path,
        id: InstallationId,
        observer: &mut Observer<'_>,
    ) -> Result<Self> {
        let game = match game {
            BBS_02_GAME => BBS_02_GAME,
            KH3_GAME => KH3_GAME,
            _ => return Err(Error::Unsupported(game.to_owned())),
        };
        let product = product_for_game(game).expect("known Unreal game");
        let executable =
            validate_game_executable(product, game, root).map_err(Error::Executable)?;
        let root = root.canonicalize()?;
        if !executable.starts_with(&root) {
            return Err(Error::Invalid("executable escaped the installation root"));
        }
        let paks_root = InstallPath::new(
            paks_root_for_game(game)
                .expect("known Unreal game")
                .replace('/', std::path::MAIN_SEPARATOR_STR),
        )
        .map_err(|_| Error::Invalid("built-in PAK path"))?;
        validate_directory_chain(&root, paks_root.as_path())?;
        let mods = root.join(paks_root.as_path()).join("~mods");
        if mods.try_exists()? {
            let metadata = fs::symlink_metadata(&mods)?;
            if metadata.file_type().is_symlink() || !metadata.is_dir() {
                return Err(Error::Invalid("~mods is not a regular directory"));
            }
        }
        let executable_digest = hash(&executable, "checking-executable", observer)?;
        Ok(Self {
            game,
            root,
            id,
            executable,
            executable_digest,
            paks_root,
            fingerprint: format!("unreal-pak:{game}:{executable_digest}"),
        })
    }

    #[must_use]
    pub fn fingerprint(&self) -> &str {
        &self.fingerprint
    }

    #[must_use]
    pub const fn executable_digest(&self) -> Digest {
        self.executable_digest
    }

    pub fn validate_plan(&self, plan: &PatchPlan, observer: &mut Observer<'_>) -> Result<()> {
        let operations = validate_plan(plan, self.id)?;
        for (index, _) in operations.iter().enumerate() {
            check(
                observer,
                "validating-paks",
                index as u64 + 1,
                operations.len() as u64,
            )?;
        }
        self.revalidate(observer)
    }

    /// Streams every opaque package into adapter-owned staging outside the game.
    pub fn prepare(
        &self,
        plan: &PatchPlan,
        content: &dyn ContentProvider,
        parent: &Path,
        observer: &mut Observer<'_>,
    ) -> Result<PreparedUnrealPakBuild> {
        let operations = validate_plan(plan, self.id)?;
        self.revalidate(observer)?;
        let parent = parent.canonicalize()?;
        if parent.starts_with(&self.root) || self.root.starts_with(&parent) {
            return Err(Error::Invalid("staging must be outside the installation"));
        }
        let required = operations
            .iter()
            .try_fold(STAGING_MARGIN, |total, content| {
                total
                    .checked_add(content.size)
                    .ok_or(Error::Invalid("staging size"))
            })?;
        let available = available_space(&parent)?;
        if required > available {
            return Err(Error::Space {
                required,
                available,
            });
        }
        let temporary = tempfile::Builder::new()
            .prefix(&format!("moogle-{}-pak-stage-", self.game))
            .tempdir_in(parent)?;
        let mut changes = Vec::with_capacity(operations.len());
        let operation_total = operations.len();
        for (index, content_ref) in operations.into_iter().enumerate() {
            check(
                observer,
                "staging-paks",
                index as u64,
                operation_total as u64,
            )?;
            let staged_name = format!("{index:04}.pak");
            let staged_path =
                InstallPath::new(&staged_name).map_err(|_| Error::Invalid("staged PAK path"))?;
            let output_path = temporary.path().join(&staged_name);
            let mut output = File::create_new(&output_path)?;
            copy_content(content, content_ref, &mut output, observer)?;
            output.sync_all()?;
            drop(output);
            let destination = self.destination(index, content_ref)?;
            if self.root.join(destination.as_path()).try_exists()? {
                return Err(Error::Invalid(
                    "managed PAK destination already exists outside the active snapshot",
                ));
            }
            changes.push(StagedChange {
                destination,
                staged_path,
                new_digest: content_ref.digest,
                original_digest: None,
            });
        }
        check(
            observer,
            "staging-paks",
            operation_total as u64,
            operation_total as u64,
        )?;
        let build = StagedBuild {
            plan_id: plan.id(),
            staging_root: temporary.path().to_owned(),
            changes,
        };
        let prepared = PreparedUnrealPakBuild {
            _temporary: temporary,
            root: self.root.clone(),
            plan: plan.clone(),
            build,
            executable: self.executable.clone(),
            executable_digest: self.executable_digest,
        };
        prepared.validate(prepared.build(), observer)?;
        Ok(prepared)
    }

    fn destination(&self, index: usize, content: &ContentRef) -> Result<InstallPath> {
        let id = content.package.as_str();
        let compact_id = id
            .bytes()
            .filter(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_'))
            .take(48)
            .map(char::from)
            .collect::<String>();
        let file = format!(
            "Moogle_{index:06}_{compact_id}_{digest}_P.pak",
            digest = &content.digest.to_hex()[..16]
        );
        InstallPath::new(self.paks_root.as_path().join("~mods").join(file))
            .map_err(|_| Error::Invalid("managed PAK destination"))
    }

    fn revalidate(&self, observer: &mut Observer<'_>) -> Result<()> {
        validate_directory_chain(&self.root, self.paks_root.as_path())?;
        if hash(&self.executable, "checking-executable", observer)? != self.executable_digest {
            return Err(Error::Changed);
        }
        Ok(())
    }
}

impl PreparedUnrealPakBuild {
    #[must_use]
    pub const fn build(&self) -> &StagedBuild {
        &self.build
    }

    /// Commits the complete profile through the durable filesystem journal.
    pub fn install(
        &self,
        build_observer: &mut Observer<'_>,
        install_observer: &mut dyn FnMut(InstallEvent) -> InstallControl,
    ) -> Result<TransactionId> {
        if hash(&self.executable, "checking-executable", build_observer)? != self.executable_digest
        {
            return Err(Error::Changed);
        }
        let mut installer = FileInstaller::open(&self.root, self.plan.installation())?;
        Ok(installer.install(
            &self.plan,
            &self.build,
            |snapshot| {
                self.validate(snapshot, build_observer)
                    .map_err(|error| InstallError::Io(std::io::Error::other(error.to_string())))
            },
            install_observer,
        )?)
    }

    fn validate(&self, snapshot: &StagedBuild, observer: &mut Observer<'_>) -> Result<()> {
        if snapshot.plan_id != self.plan.id() || snapshot.changes.len() != self.build.changes.len()
        {
            return Err(Error::Changed);
        }
        let expected = self
            .build
            .changes
            .iter()
            .map(|change| (&change.destination, change.new_digest))
            .collect::<BTreeSet<_>>();
        let actual = snapshot
            .changes
            .iter()
            .map(|change| (&change.destination, change.new_digest))
            .collect::<BTreeSet<_>>();
        if actual != expected
            || snapshot
                .changes
                .iter()
                .any(|change| change.original_digest.is_some())
        {
            return Err(Error::Changed);
        }
        for (index, change) in snapshot.changes.iter().enumerate() {
            let path = snapshot.staging_root.join(change.staged_path.as_path());
            if hash(&path, "verifying-staged-paks", observer)? != change.new_digest {
                return Err(Error::Changed);
            }
            check(
                observer,
                "verifying-staged-paks",
                index as u64 + 1,
                snapshot.changes.len() as u64,
            )?;
        }
        Ok(())
    }
}

fn validate_plan(plan: &PatchPlan, installation: InstallationId) -> Result<Vec<&ContentRef>> {
    if plan.installation() != installation {
        return Err(Error::Invalid("plan belongs to a different installation"));
    }
    if plan.operations().is_empty() || plan.operations().len() > MAX_PAKS {
        return Err(Error::Invalid("PAK operation count"));
    }
    let mut targets = BTreeSet::new();
    let mut content = Vec::with_capacity(plan.operations().len());
    for operation in plan.operations() {
        let AssetTarget::Path(target) = &operation.target else {
            return Err(Error::Unsupported(format!("{:?}", operation.target)));
        };
        let Some(name) = target.as_str().strip_prefix(TARGET_PREFIX) else {
            return Err(Error::Unsupported(target.to_string()));
        };
        let Some(digest) = name.strip_suffix(".pak") else {
            return Err(Error::Unsupported(target.to_string()));
        };
        if digest.len() != 64
            || !digest.bytes().all(|byte| byte.is_ascii_hexdigit())
            || !targets.insert(digest.to_ascii_lowercase())
        {
            return Err(Error::Unsupported(target.to_string()));
        }
        let PatchAction::Add(content_ref) = &operation.action else {
            return Err(Error::Unsupported(target.to_string()));
        };
        if content_ref.size == 0
            || content_ref.size > MAX_PAK_BYTES
            || !content_ref
                .path
                .as_str()
                .to_ascii_lowercase()
                .ends_with(".pak")
            || content_ref.digest.to_hex() != digest.to_ascii_lowercase()
        {
            return Err(Error::Unsupported(target.to_string()));
        }
        content.push(content_ref);
    }
    Ok(content)
}

fn copy_content(
    provider: &dyn ContentProvider,
    content: &ContentRef,
    output: &mut dyn Write,
    observer: &mut Observer<'_>,
) -> Result<()> {
    struct VerifiedWriter<'a> {
        output: &'a mut dyn Write,
        observer: &'a mut Observer<'a>,
        expected: u64,
        copied: u64,
        digest: Sha256,
    }
    impl Write for VerifiedWriter<'_> {
        fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
            let next = self
                .copied
                .checked_add(bytes.len() as u64)
                .ok_or_else(|| std::io::Error::other("PAK size overflow"))?;
            if next > self.expected {
                return Err(std::io::Error::other("PAK exceeds declared size"));
            }
            if !(self.observer)(BuildEvent {
                phase: "copying-pak",
                completed: self.copied,
                total: self.expected,
            }) {
                return Err(std::io::Error::other("PAK staging cancelled"));
            }
            self.output.write_all(bytes)?;
            self.digest.update(bytes);
            self.copied = next;
            Ok(bytes.len())
        }

        fn flush(&mut self) -> std::io::Result<()> {
            self.output.flush()
        }
    }
    let mut writer = VerifiedWriter {
        output,
        observer,
        expected: content.size,
        copied: 0,
        digest: Sha256::new(),
    };
    provider
        .copy_to(content, &mut writer)
        .map_err(|error| match error {
            AdapterError::Cancelled => Error::Cancelled,
            other => Error::Io(std::io::Error::other(other.to_string())),
        })?;
    if writer.copied != content.size
        || Digest::new(writer.digest.finalize().into()) != content.digest
    {
        return Err(Error::Changed);
    }
    check(
        writer.observer,
        "copying-pak",
        writer.copied,
        writer.expected,
    )
}

fn validate_directory_chain(root: &Path, relative: &Path) -> Result<()> {
    let mut current = root.to_owned();
    for component in relative.components() {
        current.push(component);
        let metadata = fs::symlink_metadata(&current)?;
        if metadata.file_type().is_symlink() || !metadata.is_dir() {
            return Err(Error::Invalid("PAK directory is not a regular directory"));
        }
    }
    Ok(())
}

fn hash(path: &Path, phase: &'static str, observer: &mut Observer<'_>) -> Result<Digest> {
    let mut file = File::open(path)?;
    let total = file.metadata()?.len();
    let mut completed = 0_u64;
    let mut digest = Sha256::new();
    let mut buffer = [0_u8; 256 * 1024];
    loop {
        if !observer(BuildEvent {
            phase,
            completed,
            total,
        }) {
            return Err(Error::Cancelled);
        }
        let count = file.read(&mut buffer)?;
        if count == 0 {
            break;
        }
        digest.update(&buffer[..count]);
        completed += count as u64;
    }
    if !observer(BuildEvent {
        phase,
        completed,
        total,
    }) {
        return Err(Error::Cancelled);
    }
    Ok(Digest::new(digest.finalize().into()))
}

fn check(
    observer: &mut Observer<'_>,
    phase: &'static str,
    completed: u64,
    total: u64,
) -> Result<()> {
    observer(BuildEvent {
        phase,
        completed,
        total,
    })
    .then_some(())
    .ok_or(Error::Cancelled)
}

#[cfg(test)]
mod tests;
