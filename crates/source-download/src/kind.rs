//! The files that can be downloaded directly.

const GIB: u64 = 1024 * 1024 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SourceKind {
    Khmod,
    UnrealPak,
    Kh1PcPatch,
    Kh2PcPatch,
    ComPcPatch,
    BbsPcPatch,
    DddPcPatch,
    /// The mods of Kingdom Hearts DS Project Editor. Each game has its own extension.
    DaysProject,
    RecodedProject,
}

impl SourceKind {
    const ALL: [Self; 9] = [
        Self::Khmod,
        Self::UnrealPak,
        Self::Kh1PcPatch,
        Self::Kh2PcPatch,
        Self::ComPcPatch,
        Self::BbsPcPatch,
        Self::DddPcPatch,
        Self::DaysProject,
        Self::RecodedProject,
    ];

    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Khmod => "khmod",
            Self::UnrealPak => "unreal-pak",
            Self::Kh1PcPatch => "kh1pcpatch",
            Self::Kh2PcPatch => "kh2pcpatch",
            Self::ComPcPatch => "compcpatch",
            Self::BbsPcPatch => "bbspcpatch",
            Self::DddPcPatch => "dddpcpatch",
            Self::DaysProject => "days",
            Self::RecodedProject => "recoded",
        }
    }

    /// The kind of the file at the end of a URL.
    pub(crate) fn from_path(path: &str) -> Option<Self> {
        let (_, extension) = path.rsplit_once('.')?;
        Self::ALL
            .into_iter()
            .find(|kind| kind.extension().eq_ignore_ascii_case(extension))
    }

    pub(crate) const fn extension(self) -> &'static str {
        match self {
            Self::UnrealPak => "pak",
            other => other.as_str(),
        }
    }

    pub(crate) const fn max_bytes(self) -> u64 {
        match self {
            Self::UnrealPak => 16 * GIB,
            _ => 8 * GIB,
        }
    }
}
