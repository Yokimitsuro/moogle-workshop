//! The commands of the program and their options.

use clap::{Args, Parser, Subcommand};
use std::path::PathBuf;

#[derive(Debug, Parser)]
#[command(
    name = "moogle-workshop",
    version,
    about = "Moogle Workshop: independent multigame KH Mod Manager"
)]
pub struct Cli {
    #[command(subcommand)]
    pub command: Command,
}

/// Where the files of a game are.
#[derive(Debug, Args)]
pub struct GameFolder {
    /// Folder where the collection is installed.
    #[arg(long)]
    pub root: PathBuf,
    /// Folder of the packages inside Image (e.g. dt); not the UI language.
    #[arg(long)]
    pub language: String,
}

#[derive(Debug, Args)]
pub struct InspectGame {
    #[command(flatten)]
    pub folder: GameFolder,
    /// Optional game file, e.g. al01.ard, whose remastered files to list.
    #[arg(long)]
    pub asset: Option<String>,
}

#[derive(Debug, Args)]
pub struct CheckMod {
    pub package: PathBuf,
    #[command(flatten)]
    pub folder: GameFolder,
    /// Exact variant ID from the package manifest.
    #[arg(long)]
    pub variant: String,
    /// Existing directory outside the game for temporary files.
    #[arg(long)]
    pub staging_parent: PathBuf,
}

#[derive(Debug, Args)]
pub struct SavedProfile {
    /// Absolute path to the Moogle Workshop library.json file.
    #[arg(long)]
    pub library: PathBuf,
    /// Profile UUID stored in the library.
    #[arg(long)]
    pub profile: String,
    #[command(flatten)]
    pub folder: GameFolder,
}

#[derive(Debug, Subcommand)]
pub enum Command {
    /// Lists the packages of KH1. Never extracts or changes installed files.
    InspectKh1(InspectGame),
    /// Lists the packages of Re:Chain of Memories. Never extracts or changes installed files.
    InspectRecom(InspectGame),
    /// Lists the packages of KH2. Never extracts or changes installed files.
    InspectKh2(InspectGame),
    /// Lists the packages of Birth by Sleep. Never extracts or changes installed files.
    InspectBbs(InspectGame),
    /// Lists the packages of Dream Drop Distance. Never extracts or changes installed files.
    InspectDdd(InspectGame),
    /// Builds a KH1 .khmod in a temporary folder, then discards it. No installation.
    CheckKh1Mod(CheckMod),
    /// Builds a Re:Chain of Memories .khmod in a temporary folder, then discards it.
    CheckRecomMod(CheckMod),
    /// Builds a KH2 .khmod in a temporary folder, then discards it. No installation.
    CheckKh2Mod(CheckMod),
    /// Builds a Birth by Sleep .khmod in a temporary folder, then discards it.
    CheckBbsMod(CheckMod),
    /// Builds a Dream Drop Distance .khmod in a temporary folder, then discards it.
    CheckDddMod(CheckMod),
    /// Says how a saved profile would be installed, without writing.
    AuditProfile(SavedProfile),
    /// Builds a saved profile in a temporary folder, then discards it.
    CheckProfile {
        #[command(flatten)]
        profile: SavedProfile,
        /// Existing directory outside the game for temporary files.
        #[arg(long)]
        staging_parent: PathBuf,
    },
    /// Prints what this version can do.
    Status,
    /// Reads the description of a package, without checking its files.
    Inspect {
        /// Local .khmod package.
        package: PathBuf,
    },
    /// Checks all the files of a package.
    Verify {
        /// Local .khmod package.
        package: PathBuf,
    },
    /// Finds the three KH installations in the supported stores.
    Discover {
        /// Additional Steam root or library. May be repeated.
        #[arg(long = "steam-root")]
        steam_roots: Vec<PathBuf>,
        /// Additional Epic LauncherInstalled.dat file. May be repeated.
        #[arg(long = "epic-manifest")]
        epic_manifests: Vec<PathBuf>,
    },
    /// Finds the three KH installations of Steam.
    DiscoverSteam {
        /// Additional Steam root, library root, or steamapps directory. May be repeated.
        #[arg(long = "root")]
        roots: Vec<PathBuf>,
    },
    /// Checks a folder that was chosen by hand. It does not write.
    ValidateInstallation {
        /// Product ID: kh-1.5-2.5, kh-2.8, or kh3.
        #[arg(long)]
        product: String,
        /// Existing product installation directory.
        #[arg(long)]
        root: PathBuf,
    },
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    const PROFILE: [&str; 8] = [
        "--library",
        r"C:\app\library.json",
        "--profile",
        "00000000-0000-4000-8000-000000000000",
        "--root",
        r"C:\games\collection",
        "--language",
        "dt",
    ];

    fn parse(command: &str, options: &[&str]) -> std::result::Result<Command, clap::Error> {
        let words = ["moogle-workshop", command];
        Cli::try_parse_from(words.iter().chain(options)).map(|cli| cli.command)
    }

    fn assert_is_profile(saved: &SavedProfile) {
        assert_eq!(saved.library, Path::new(r"C:\app\library.json"));
        assert_eq!(saved.profile, "00000000-0000-4000-8000-000000000000");
        assert_eq!(saved.folder.root, Path::new(r"C:\games\collection"));
        assert_eq!(saved.folder.language, "dt");
    }

    #[test]
    fn audit_profile_requires_explicit_library_profile_root_and_language() {
        let Ok(Command::AuditProfile(saved)) = parse("audit-profile", &PROFILE) else {
            panic!("valid audit arguments");
        };
        assert_is_profile(&saved);
        for option in 0..4 {
            let mut options = PROFILE.to_vec();
            options.drain(option * 2..option * 2 + 2);
            assert!(parse("audit-profile", &options).is_err());
        }
    }

    #[test]
    fn check_profile_requires_an_isolated_staging_parent() {
        assert!(parse("check-profile", &PROFILE).is_err());
        let options = [&PROFILE[..], &["--staging-parent", r"D:\staging"]].concat();
        let Ok(Command::CheckProfile {
            profile,
            staging_parent,
        }) = parse("check-profile", &options)
        else {
            panic!("valid profile check arguments");
        };
        assert_is_profile(&profile);
        assert_eq!(staging_parent, Path::new(r"D:\staging"));
    }
}
