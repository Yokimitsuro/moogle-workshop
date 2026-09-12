//! Game-independent domain types for Moogle Workshop.

use semver::Version;
use serde::{Deserialize, Serialize};
use std::fmt::{Display, Formatter};
use std::path::{Component, PathBuf};
use std::str::FromStr;
use thiserror::Error;
use uuid::Uuid;

const MAX_ID_LENGTH: usize = 128;
const MAX_VIRTUAL_PATH_LENGTH: usize = 4096;

/// Error returned when a stable identifier is malformed.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum IdError {
    /// The identifier was empty.
    #[error("an identifier cannot be empty")]
    Empty,
    /// The identifier exceeds the supported length.
    #[error("an identifier cannot exceed {MAX_ID_LENGTH} bytes")]
    TooLong,
    /// The identifier contains a character outside the portable identifier set.
    #[error("identifier '{0}' contains unsupported characters")]
    InvalidCharacters(String),
}

fn validate_id(value: &str) -> Result<(), IdError> {
    if value.is_empty() {
        return Err(IdError::Empty);
    }
    if value.len() > MAX_ID_LENGTH {
        return Err(IdError::TooLong);
    }
    if !value
        .bytes()
        .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.'))
    {
        return Err(IdError::InvalidCharacters(value.to_owned()));
    }
    Ok(())
}

macro_rules! string_id {
    ($name:ident, $doc:literal) => {
        #[doc = $doc]
        #[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
        #[serde(try_from = "String", into = "String")]
        pub struct $name(String);

        impl $name {
            /// Creates a validated identifier.
            pub fn new(value: impl Into<String>) -> Result<Self, IdError> {
                let value = value.into();
                validate_id(&value)?;
                Ok(Self(value))
            }

            /// Returns the identifier as text.
            #[must_use]
            pub fn as_str(&self) -> &str {
                &self.0
            }
        }

        impl Display for $name {
            fn fmt(&self, formatter: &mut Formatter<'_>) -> std::fmt::Result {
                formatter.write_str(&self.0)
            }
        }

        impl FromStr for $name {
            type Err = IdError;

            fn from_str(value: &str) -> Result<Self, Self::Err> {
                Self::new(value)
            }
        }

        impl TryFrom<String> for $name {
            type Error = IdError;

            fn try_from(value: String) -> Result<Self, Self::Error> {
                Self::new(value)
            }
        }

        impl From<$name> for String {
            fn from(value: $name) -> Self {
                value.0
            }
        }
    };
}

string_id!(
    GameId,
    "Stable identifier for a game supported by an adapter."
);
string_id!(
    EditionId,
    "Stable identifier for a game edition or release family."
);
string_id!(
    StoreId,
    "Stable identifier for a store, emulator, or distribution source."
);
string_id!(
    AdapterId,
    "Stable identifier for a game adapter implementation."
);
string_id!(ModId, "Stable identifier for a mod package.");
string_id!(
    AssetNamespace,
    "Adapter-owned namespace for an opaque asset key."
);
string_id!(AssetKey, "Adapter-owned opaque asset key.");
string_id!(
    AssetPartition,
    "Adapter-owned storage partition containing a named asset."
);

macro_rules! uuid_id {
    ($name:ident, $doc:literal) => {
        #[doc = $doc]
        #[derive(
            Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize,
        )]
        #[serde(transparent)]
        pub struct $name(Uuid);

        impl $name {
            /// Creates a new random identifier.
            #[must_use]
            pub fn new() -> Self {
                Self(Uuid::new_v4())
            }

            /// Returns the underlying UUID.
            #[must_use]
            pub fn as_uuid(self) -> Uuid {
                self.0
            }
        }

        impl Default for $name {
            fn default() -> Self {
                Self::new()
            }
        }

        impl Display for $name {
            fn fmt(&self, formatter: &mut Formatter<'_>) -> std::fmt::Result {
                Display::fmt(&self.0, formatter)
            }
        }

        impl FromStr for $name {
            type Err = uuid::Error;

            fn from_str(value: &str) -> Result<Self, Self::Err> {
                Uuid::parse_str(value).map(Self)
            }
        }
    };
}

uuid_id!(
    InstallationId,
    "Unique identifier for a detected installation."
);
uuid_id!(ProfileId, "Unique identifier for a local mod profile.");
uuid_id!(PlanId, "Unique identifier for an immutable patch plan.");
uuid_id!(
    TransactionId,
    "Unique identifier for an installation transaction."
);

/// A normalized, game-relative path independent of the host filesystem.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct VirtualPath(String);

/// Error returned when a virtual game path is unsafe or ambiguous.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum VirtualPathError {
    /// No path was provided.
    #[error("a virtual path cannot be empty")]
    Empty,
    /// The path exceeds the supported size.
    #[error("a virtual path cannot exceed {MAX_VIRTUAL_PATH_LENGTH} bytes")]
    TooLong,
    /// The path is absolute or contains a host-specific prefix.
    #[error("virtual path '{0}' must be relative")]
    Absolute(String),
    /// The path contains an empty, current, or parent segment.
    #[error("virtual path '{0}' contains an unsafe segment")]
    UnsafeSegment(String),
    /// The path contains a NUL byte or a host drive separator.
    #[error("virtual path '{0}' contains a forbidden character")]
    ForbiddenCharacter(String),
}

impl VirtualPath {
    /// Normalizes separators and validates a virtual path.
    pub fn new(value: impl Into<String>) -> Result<Self, VirtualPathError> {
        let original = value.into();
        if original.is_empty() {
            return Err(VirtualPathError::Empty);
        }
        if original.len() > MAX_VIRTUAL_PATH_LENGTH {
            return Err(VirtualPathError::TooLong);
        }

        let normalized = original.replace('\\', "/");
        if normalized.starts_with('/') {
            return Err(VirtualPathError::Absolute(original));
        }
        if normalized.contains('\0') || normalized.contains(':') {
            return Err(VirtualPathError::ForbiddenCharacter(original));
        }
        if normalized
            .split('/')
            .any(|segment| segment.is_empty() || matches!(segment, "." | ".."))
        {
            return Err(VirtualPathError::UnsafeSegment(original));
        }

        Ok(Self(normalized))
    }

    /// Returns the normalized path using `/` separators.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl Display for VirtualPath {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(&self.0)
    }
}

impl TryFrom<String> for VirtualPath {
    type Error = VirtualPathError;

    fn try_from(value: String) -> Result<Self, Self::Error> {
        Self::new(value)
    }
}

impl From<VirtualPath> for String {
    fn from(value: VirtualPath) -> Self {
        value.0
    }
}

/// A safe path relative to an installation or transaction directory.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(try_from = "PathBuf", into = "PathBuf")]
pub struct InstallPath(PathBuf);

/// Error returned when an installation-relative path could escape its root.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum InstallPathError {
    /// No path components were provided.
    #[error("an installation path cannot be empty")]
    Empty,
    /// The path is absolute or contains a prefix, parent, or current component.
    #[error("installation path '{0}' is not safely relative")]
    Unsafe(PathBuf),
}

impl InstallPath {
    /// Creates a validated relative host path.
    pub fn new(path: impl Into<PathBuf>) -> Result<Self, InstallPathError> {
        let path = path.into();
        if path.as_os_str().is_empty() {
            return Err(InstallPathError::Empty);
        }
        if path
            .components()
            .any(|component| !matches!(component, Component::Normal(_)))
        {
            return Err(InstallPathError::Unsafe(path));
        }
        Ok(Self(path))
    }

    /// Returns the relative path.
    #[must_use]
    pub fn as_path(&self) -> &std::path::Path {
        &self.0
    }
}

impl TryFrom<PathBuf> for InstallPath {
    type Error = InstallPathError;

    fn try_from(value: PathBuf) -> Result<Self, Self::Error> {
        Self::new(value)
    }
}

impl From<InstallPath> for PathBuf {
    fn from(value: InstallPath) -> Self {
        value.0
    }
}

/// Supported host operating system for installation discovery.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum HostPlatform {
    /// Microsoft Windows.
    Windows,
    /// A Linux host, including Steam Deck.
    Linux,
    /// Apple macOS.
    MacOs,
    /// A future or externally supplied host identifier.
    Other(String),
}

/// Positive evidence used to identify a game installation and build.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DetectionEvidence {
    /// Adapter-defined kind of evidence.
    pub kind: String,
    /// File or directory that supplied the evidence.
    pub path: PathBuf,
    /// Human-readable observed value or digest.
    pub observed: String,
}

/// Build identity established by adapter-specific evidence.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GameBuild {
    /// A semantic version when the distribution exposes one.
    pub version: Option<Version>,
    /// Stable adapter-defined build fingerprint.
    pub fingerprint: String,
}

/// A detected installation that has not yet been modified.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GameInstallation {
    /// Unique local identity.
    pub id: InstallationId,
    /// Logical game identity.
    pub game: GameId,
    /// Edition or collection identity.
    pub edition: EditionId,
    /// Store, emulator, or distribution identity.
    pub store: StoreId,
    /// Host path containing the installation.
    pub root: PathBuf,
    /// Positively identified build.
    pub build: GameBuild,
    /// Evidence used to reach the detection result.
    pub evidence: Vec<DetectionEvidence>,
}

/// SHA-256 digest used for immutable content and transaction verification.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct Digest([u8; 32]);

/// Error returned when a SHA-256 digest is not exactly 64 hexadecimal characters.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum DigestParseError {
    /// The encoded digest has the wrong length.
    #[error("a SHA-256 digest must contain exactly 64 hexadecimal characters")]
    InvalidLength,
    /// The encoded digest contains a non-hexadecimal character.
    #[error("SHA-256 digest contains a non-hexadecimal character at byte {0}")]
    InvalidCharacter(usize),
}

impl Digest {
    /// Creates a digest from its raw bytes.
    #[must_use]
    pub const fn new(bytes: [u8; 32]) -> Self {
        Self(bytes)
    }

    /// Returns the digest bytes.
    #[must_use]
    pub const fn as_bytes(&self) -> &[u8; 32] {
        &self.0
    }

    /// Formats the digest as lower-case hexadecimal.
    #[must_use]
    pub fn to_hex(self) -> String {
        const HEX: &[u8; 16] = b"0123456789abcdef";
        let mut output = String::with_capacity(64);
        for byte in self.0 {
            output.push(char::from(HEX[usize::from(byte >> 4)]));
            output.push(char::from(HEX[usize::from(byte & 0x0f)]));
        }
        output
    }
}

impl Display for Digest {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(&self.to_hex())
    }
}

impl FromStr for Digest {
    type Err = DigestParseError;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        if value.len() != 64 {
            return Err(DigestParseError::InvalidLength);
        }

        let mut bytes = [0_u8; 32];
        for (index, pair) in value.as_bytes().as_chunks::<2>().0.iter().enumerate() {
            let high = decode_hex(pair[0]).ok_or(DigestParseError::InvalidCharacter(index * 2))?;
            let low =
                decode_hex(pair[1]).ok_or(DigestParseError::InvalidCharacter(index * 2 + 1))?;
            bytes[index] = (high << 4) | low;
        }
        Ok(Self(bytes))
    }
}

impl TryFrom<String> for Digest {
    type Error = DigestParseError;

    fn try_from(value: String) -> Result<Self, Self::Error> {
        Self::from_str(&value)
    }
}

impl From<Digest> for String {
    fn from(value: Digest) -> Self {
        value.to_hex()
    }
}

const fn decode_hex(byte: u8) -> Option<u8> {
    match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'a'..=b'f' => Some(byte - b'a' + 10),
        b'A'..=b'F' => Some(byte - b'A' + 10),
        _ => None,
    }
}

/// A game asset identified either by path or by an adapter-owned opaque key.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum AssetTarget {
    /// A named asset in a virtual game filesystem.
    Path(VirtualPath),
    /// A named asset constrained to one adapter-owned storage partition.
    PartitionedPath {
        /// Exact storage partition interpreted by the owning adapter.
        partition: AssetPartition,
        /// Virtual path inside that partition.
        path: VirtualPath,
    },
    /// A hashed or otherwise opaque asset identifier.
    Opaque {
        /// Meaning of the opaque key.
        namespace: AssetNamespace,
        /// Key interpreted by the owning adapter.
        key: AssetKey,
    },
}

/// Immutable content contained in a mod package.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ContentRef {
    /// Package that owns the content.
    pub package: ModId,
    /// Safe path inside the package.
    pub path: VirtualPath,
    /// Uncompressed content size.
    pub size: u64,
    /// Expected SHA-256 digest.
    pub digest: Digest,
}

/// A stable selector for one entry inside a bounded archive.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum ArchiveEntrySelector {
    /// Zero-based directory position. This is the only selector enabled until
    /// symbolic entry kinds have independent, documented mappings.
    Position(u32),
    /// Exact numeric kind and up-to-four-byte ASCII name.
    Named {
        /// Numeric entry kind recorded by the archive directory.
        kind: u16,
        /// Raw four-byte name, including zero padding.
        name: [u8; 4],
    },
    /// Exact portable file name in a BBS ARC directory.
    Name(String),
}

/// Independently implemented container formats understood by game adapters.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ArchiveFormat {
    /// Version-one BAR directory and payload layout.
    BarV1,
    /// Version-one BAR initialized with the player motion-set header when absent.
    BarV1Player,
    /// Version-one BAR initialized with the raw motion-set header when absent.
    BarV1Raw,
    /// KH2 indexed IMGD image container.
    Imgz,
    /// Birth by Sleep inner ARC directory and payload layout.
    BbsArc,
}

/// Independently implemented structured list-table patch formats.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ListPatchKind {
    /// KH1 ARD fixed-size resource-name table.
    Kh1ArdResource,
    /// KH2 treasure table: type-3 header and fixed 12-byte records.
    Kh2Treasure,
    /// KH2 command table: type-2 header and fixed 48-byte records.
    Kh2Command,
    /// KH2 skeleton table: type-1 header and fixed 8-byte records.
    Kh2Skeleton,
    /// KH2 object-entry table: version/count header and fixed 96-byte records.
    Kh2ObjectEntry,
    /// KH2 localset table: version/count header and fixed 4-byte records.
    Kh2LocalSet,
    /// KH2 item and item-stat tables stored together in `03system.bin`.
    Kh2Item,
    /// KH2 shop, inventory, product, and valid-product tables in `03system.bin`.
    Kh2Shop,
    /// KH2 talk-message routing table stored in a world libretto BAR.
    Kh2Libretto,
    /// KH2 pause-menu selection table stored in `14mission.bin`.
    Kh2Selection,
    /// KH2 form and summon level table stored in `00battle.bin`.
    Kh2FormLevel,
    /// KH2 fixed enemy level-parameter table stored in `00battle.bin`.
    Kh2LevelParams,
    /// KH2 character level-up table stored in `00battle.bin`.
    Kh2LevelUp,
    /// KH2 event bonus-reward table stored in `00battle.bin`.
    Kh2Bonus,
    /// KH2 enemy prize/drop table stored in `00battle.bin`.
    Kh2Prize,
    /// KH2 world battle-level table stored in `00battle.bin`.
    Kh2BattleLevel,
    /// KH2 magic table stored in `00battle.bin`.
    Kh2Magic,
    /// KH2 limit table stored in `00battle.bin`.
    Kh2Limit,
    /// KH2 voice table stored in `00battle.bin`.
    Kh2Voice,
    /// KH2 enemy-parameter table stored in `00battle.bin`.
    Kh2EnemyParams,
    /// KH2 single-record system-parameter table stored inside `03system.bin`.
    Kh2SystemParams,
    /// KH2 attack-parameter table stored in `00battle.bin`.
    Kh2AttackParams,
    /// KH2 per-world sound environment and footstep table.
    Kh2SoundInfo,
    /// KH2 weapon-entity pointer and object-id table stored in `03system.bin`.
    Kh2Went,
    /// KH2 member and party-index table stored in `03system.bin`.
    Kh2Member,
    /// KH2 per-world area-information table stored in `03system.bin`.
    Kh2AreaInfo,
    /// KH2 localized place-name table stored in a world entry of a place BAR.
    Kh2Place,
    /// KH2 Final Mix puzzle-piece table stored in `15jigsaw.bin`.
    Kh2Jigsaw,
    /// KH2 movement-ability table stored in the nested `pref/fmab` route.
    Kh2Fmab,
    /// KH2 party-parameter table stored in the nested `pref/prty` route.
    Kh2PartyParams,
    /// KH2 player-parameter table stored in the `plrp` entry.
    Kh2PlayerParams,
    /// KH2 synthesis recipe table stored in the `reci` entry of `mixdata.bar`.
    Kh2SynthesisRecipe,
    /// KH2 synthesis condition table stored in the `cond` entry of `mixdata.bar`.
    Kh2SynthesisCondition,
    /// KH2 synthesis level table stored in the `leve` entry of `mixdata.bar`.
    Kh2SynthesisLevel,
}

/// Language column used by a declarative KH2 message patch.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum MessageLanguage {
    English,
    French,
    German,
    Italian,
    Spanish,
    Japanese,
}

/// Independently implemented structured message formats.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum MessagePatchKind {
    /// KH2 system-message list using the selected language column.
    Kh2System { language: MessageLanguage },
}

/// One ordered mutation inside an archive recipe.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ArchiveEntryRecipe {
    /// Entry selected from the unmodified parent archive.
    pub selector: ArchiveEntrySelector,
    /// Replacement or nested transformation applied to that entry.
    pub action: ArchiveEntryAction,
}

/// Leaf and recursive actions supported by the native recipe tree.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum ArchiveEntryAction {
    /// Replace the selected entry with immutable package content.
    Replace(ContentRef),
    /// Replace the selected entry with another verified original game asset.
    CopyOriginal(AssetTarget),
    /// Apply one or more ordered declarative patches to a selected list entry.
    ListPatch {
        /// Binary table layout and patch schema.
        kind: ListPatchKind,
        /// Verified patches in low-to-high precedence order.
        patches: Vec<ContentRef>,
    },
    /// Apply ordered declarative text patches to a selected message-list entry.
    MessagePatch {
        /// Binary message layout and language column.
        kind: MessagePatchKind,
        /// Verified YAML patches in low-to-high precedence order.
        patches: Vec<ContentRef>,
    },
    /// Compile one verified declarative spawnpoint source for a type-12 entry.
    SpawnPoint {
        /// Verified spawnpoint YAML.
        source: ContentRef,
    },
    /// Apply ordered declarative patches to a KH2 area-script entry.
    AreaDataScript {
        /// Verified script sources in low-to-high precedence order.
        sources: Vec<ContentRef>,
    },
    /// Transform the selected entry as another bounded archive.
    Transform(Box<ArchiveRecipe>),
}

/// A bounded native recipe for rebuilding an archive without extracting it in full.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ArchiveRecipe {
    /// Archive format owned and validated by the selected game adapter.
    pub format: ArchiveFormat,
    /// Entry mutations in author-declared order.
    pub entries: Vec<ArchiveEntryRecipe>,
}

impl ArchiveRecipe {
    /// Returns the conservative sum of immutable leaf payload sizes.
    pub fn required_staging_bytes(&self) -> Result<u64, PlanError> {
        fn action_size(action: &ArchiveEntryAction) -> Result<u64, PlanError> {
            match action {
                ArchiveEntryAction::Replace(content) => Ok(content.size),
                ArchiveEntryAction::CopyOriginal(_) => Ok(0),
                ArchiveEntryAction::ListPatch { patches, .. } => {
                    patches.iter().try_fold(0_u64, |total, patch| {
                        total
                            .checked_add(patch.size)
                            .ok_or(PlanError::StagingSizeOverflow)
                    })
                }
                ArchiveEntryAction::MessagePatch { patches, .. } => {
                    patches.iter().try_fold(0_u64, |total, patch| {
                        total
                            .checked_add(patch.size)
                            .ok_or(PlanError::StagingSizeOverflow)
                    })
                }
                ArchiveEntryAction::SpawnPoint { source } => Ok(source.size),
                ArchiveEntryAction::AreaDataScript { sources } => {
                    sources.iter().try_fold(0_u64, |total, source| {
                        total
                            .checked_add(source.size)
                            .ok_or(PlanError::StagingSizeOverflow)
                    })
                }
                ArchiveEntryAction::Transform(recipe) => recipe.required_staging_bytes(),
            }
        }

        self.entries.iter().try_fold(0_u64, |total, entry| {
            total
                .checked_add(action_size(&entry.action)?)
                .ok_or(PlanError::StagingSizeOverflow)
        })
    }
}

/// Declarative operation against one target asset.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum PatchAction {
    /// Replace an existing asset with immutable content.
    Replace(ContentRef),
    /// Replace an asset with another verified original game asset.
    CopyOriginal(AssetTarget),
    /// Add content when the adapter supports extending the container.
    Add(ContentRef),
    /// Remove an asset when the adapter explicitly supports removal.
    Remove,
    /// Apply one or more ordered declarative patches to a root list table.
    ListPatch {
        /// Binary table layout and patch schema.
        kind: ListPatchKind,
        /// Verified patches in low-to-high precedence order.
        patches: Vec<ContentRef>,
    },
    /// Rebuild an existing archive using a bounded native recipe tree.
    Transform(ArchiveRecipe),
}

impl PatchAction {
    /// Returns every immutable package payload referenced by this action.
    #[must_use]
    pub fn content_refs(&self) -> Vec<&ContentRef> {
        fn recipe_refs<'a>(recipe: &'a ArchiveRecipe, output: &mut Vec<&'a ContentRef>) {
            for entry in &recipe.entries {
                match &entry.action {
                    ArchiveEntryAction::Replace(content) => output.push(content),
                    ArchiveEntryAction::CopyOriginal(_) => {}
                    ArchiveEntryAction::ListPatch { patches, .. } => {
                        output.extend(patches);
                    }
                    ArchiveEntryAction::MessagePatch { patches, .. } => {
                        output.extend(patches);
                    }
                    ArchiveEntryAction::SpawnPoint { source } => output.push(source),
                    ArchiveEntryAction::AreaDataScript { sources } => {
                        output.extend(sources);
                    }
                    ArchiveEntryAction::Transform(recipe) => recipe_refs(recipe, output),
                }
            }
        }

        match self {
            Self::Replace(content) | Self::Add(content) => vec![content],
            Self::Remove | Self::CopyOriginal(_) => Vec::new(),
            Self::ListPatch { patches, .. } => patches.iter().collect(),
            Self::Transform(recipe) => {
                let mut output = Vec::new();
                recipe_refs(recipe, &mut output);
                output
            }
        }
    }
}

/// One ordered operation in a patch plan.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PatchOperation {
    /// Mod that requested the operation.
    pub source_mod: ModId,
    /// Asset affected by the operation.
    pub target: AssetTarget,
    /// Requested declarative action.
    pub action: PatchAction,
}

/// Immutable, deterministic operations prepared for one installation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PatchPlan {
    /// Unique plan identity.
    id: PlanId,
    /// Installation this plan was computed against.
    installation: InstallationId,
    /// Ordered operations, from lowest to highest precedence.
    operations: Vec<PatchOperation>,
    /// Operation indexes that may be skipped only when their target is absent.
    #[serde(default)]
    optional_target_operations: Vec<usize>,
    /// Conservative staging-space requirement.
    required_staging_bytes: u64,
}

/// Failure while constructing a patch plan.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum PlanError {
    /// Content sizes exceeded the supported range.
    #[error("patch plan staging size overflowed u64")]
    StagingSizeOverflow,
    /// An optional-target marker did not identify an operation in the plan.
    #[error("optional target operation index {0} is outside the patch plan")]
    InvalidOptionalTargetIndex(usize),
}

impl PatchPlan {
    /// Creates a plan and calculates its conservative content size.
    pub fn new(
        installation: InstallationId,
        operations: Vec<PatchOperation>,
    ) -> Result<Self, PlanError> {
        Self::new_with_optional_targets(installation, operations, Vec::new())
    }

    /// Creates a plan while retaining operations whose legacy targets are conditional.
    pub fn new_with_optional_targets(
        installation: InstallationId,
        operations: Vec<PatchOperation>,
        mut optional_target_operations: Vec<usize>,
    ) -> Result<Self, PlanError> {
        if let Some(index) = optional_target_operations
            .iter()
            .copied()
            .find(|index| *index >= operations.len())
        {
            return Err(PlanError::InvalidOptionalTargetIndex(index));
        }
        optional_target_operations.sort_unstable();
        optional_target_operations.dedup();
        let required_staging_bytes = operations.iter().try_fold(0_u64, |total, operation| {
            let size = match &operation.action {
                PatchAction::Replace(content) | PatchAction::Add(content) => content.size,
                PatchAction::Remove | PatchAction::CopyOriginal(_) => 0,
                PatchAction::ListPatch { patches, .. } => {
                    patches.iter().try_fold(0_u64, |total, patch| {
                        total
                            .checked_add(patch.size)
                            .ok_or(PlanError::StagingSizeOverflow)
                    })?
                }
                PatchAction::Transform(recipe) => recipe.required_staging_bytes()?,
            };
            total
                .checked_add(size)
                .ok_or(PlanError::StagingSizeOverflow)
        })?;

        Ok(Self {
            id: PlanId::new(),
            installation,
            operations,
            optional_target_operations,
            required_staging_bytes,
        })
    }

    /// Returns the immutable plan identity.
    #[must_use]
    pub const fn id(&self) -> PlanId {
        self.id
    }

    /// Returns the installation this plan targets.
    #[must_use]
    pub const fn installation(&self) -> InstallationId {
        self.installation
    }

    /// Returns operations in deterministic precedence order.
    #[must_use]
    pub fn operations(&self) -> &[PatchOperation] {
        &self.operations
    }

    /// Returns whether an operation may be skipped when, and only when, its target is absent.
    #[must_use]
    pub fn target_is_optional(&self, operation_index: usize) -> bool {
        self.optional_target_operations
            .binary_search(&operation_index)
            .is_ok()
    }

    /// Returns the conservative staging-space requirement.
    #[must_use]
    pub const fn required_staging_bytes(&self) -> u64 {
        self.required_staging_bytes
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn virtual_paths_normalize_windows_separators() {
        let path = VirtualPath::new("obj\\P_EX100.mdlx").expect("path should be valid");
        assert_eq!(path.as_str(), "obj/P_EX100.mdlx");
    }

    #[test]
    fn virtual_paths_reject_escape_attempts() {
        for candidate in ["../secret", "a/../../secret", "/absolute", "C:\\game"] {
            assert!(VirtualPath::new(candidate).is_err(), "accepted {candidate}");
        }
    }

    #[test]
    fn install_paths_reject_parent_components() {
        assert!(InstallPath::new("packages/../game.pkg").is_err());
        assert!(InstallPath::new("packages/game.pkg").is_ok());
    }

    #[test]
    fn identifiers_use_a_portable_character_set() {
        assert!(GameId::new("kh2.pc").is_ok());
        assert!(GameId::new("kh2/pc").is_err());
        assert!(AssetPartition::new("kh2_fifth").is_ok());
        assert!(AssetPartition::new("../kh2_fifth").is_err());
    }

    #[test]
    fn plan_sums_content_sizes() {
        let content = ContentRef {
            package: ModId::new("author.mod").expect("valid mod id"),
            path: VirtualPath::new("files/asset.bin").expect("valid content path"),
            size: 42,
            digest: Digest::new([0; 32]),
        };
        let operation = PatchOperation {
            source_mod: content.package.clone(),
            target: AssetTarget::Path(
                VirtualPath::new("target/asset.bin").expect("valid target path"),
            ),
            action: PatchAction::Replace(content),
        };

        let plan =
            PatchPlan::new(InstallationId::new(), vec![operation]).expect("plan should fit in u64");
        assert_eq!(plan.required_staging_bytes(), 42);
    }

    #[test]
    fn digest_hex_round_trips_and_rejects_invalid_input() {
        let digest = Digest::new([0xab; 32]);
        let encoded = digest.to_hex();
        assert_eq!(encoded.parse::<Digest>().expect("valid digest"), digest);
        assert!("abc".parse::<Digest>().is_err());
        assert!(format!("{}z", &encoded[..63]).parse::<Digest>().is_err());
    }

    #[test]
    fn uuid_identifiers_round_trip_through_text() {
        let profile = ProfileId::new();
        assert_eq!(
            profile
                .to_string()
                .parse::<ProfileId>()
                .expect("valid UUID"),
            profile
        );
    }
}
