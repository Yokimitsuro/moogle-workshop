//! The official version of each system.

/// A version that the application knows, for one system.
#[derive(Debug)]
pub struct Build {
    /// The name of its ZIP in every release.
    pub archive_name: &'static str,
    pub archive_size: usize,
    pub archive_sha256: &'static str,
    /// The program that opens the games.
    pub program: &'static str,
    pub program_size: u64,
    pub program_sha256: &'static str,
    pub(super) format: Format,
    /// The other files of the ZIP, with their size.
    pub(super) others: &'static [(&'static str, u64)],
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Format {
    WindowsProgram,
    AppImage,
    MacProgram,
}

pub const COLLECTION_LAUNCHER_NAME: &str = "KINGDOM HEARTS HD 1.5+2.5 Launcher.exe";

pub static WINDOWS: Build = Build {
    archive_name: "MelonMix-windows-x86_64.zip",
    archive_size: 18_015_566,
    archive_sha256: "9e9b8c6978dbb0b1e39b3c350de012aabe597d1037306eb4d31037b861facec5",
    program: "MelonMix.exe",
    program_size: 37_113_344,
    program_sha256: "af227ab8320dd2e2f2fd51efded0c3c181eb6f71725526e40fd08937ed6b2fe5",
    format: Format::WindowsProgram,
    others: &[
        ("assets/DELETE_ME", 0),
        (COLLECTION_LAUNCHER_NAME, 3_893_514),
        ("MelonMix_GameSelector.bat", 2_353),
        ("MelonMix_KHDays.bat", 168),
        ("MelonMix_KHDays.ico", 61_103),
        ("MelonMix_KHReCoded.bat", 171),
        ("MelonMix_KHReCoded.ico", 60_597),
        ("roms/DELETE_ME", 0),
    ],
};

pub static LINUX: Build = Build {
    archive_name: "MelonMix-appimage-x86_64.zip",
    archive_size: 127_011_066,
    archive_sha256: "17e6aa24876f16d052408dd5483233931129f6ad85c8356f0ed7c3617f16e725",
    program: "MelonMix.AppImage",
    program_size: 125_413_880,
    program_sha256: "0cc4f6a800233de952fdb748527fe46a8b8f83ae3613f90e44211d7c20e4e8be",
    format: Format::AppImage,
    others: &[
        ("assets/DELETE_ME", 0),
        (COLLECTION_LAUNCHER_NAME, 3_893_514),
        // Only for the collection: it opens the AppImage from Proton.
        ("MelonMix.exe", 2_932_345),
        ("MelonMix_KHDays.sh", 50),
        ("MelonMix_KHReCoded.sh", 53),
        ("roms/DELETE_ME", 0),
    ],
};

/// For Intel and Apple processors.
pub static MACOS: Build = Build {
    archive_name: "MelonMix-macOS-universal.zip",
    archive_size: 27_546_244,
    archive_sha256: "cd924b65f9e2ae5b2e58927a58abbfbdc7ab07faf199d366f200ab15a11b1f19",
    program: "MelonMix.app/Contents/MacOS/melonDS",
    program_size: 67_301_328,
    program_sha256: "27e420f51a8a43200b85a11bc09f60f29ab333520694f735838435f063da399b",
    format: Format::MacProgram,
    others: &[
        ("MelonMix.app/Contents/Info.plist", 3_483),
        ("MelonMix.app/Contents/Resources/melon.icns", 1_097_288),
        ("MelonMix.app/Contents/_CodeSignature/CodeResources", 2_442),
    ],
};

/// The version for this computer.
#[must_use]
pub fn this_system() -> &'static Build {
    if cfg!(target_os = "linux") {
        &LINUX
    } else if cfg!(target_os = "macos") {
        &MACOS
    } else {
        &WINDOWS
    }
}

/// Whether KHMelonMix can be installed on this computer.
pub const IS_SUPPORTED: bool = cfg!(any(
    target_os = "macos",
    all(any(windows, target_os = "linux"), target_arch = "x86_64")
));
/// Whether it can also be installed inside the collection.
pub const IN_COLLECTION: bool = cfg!(windows);
