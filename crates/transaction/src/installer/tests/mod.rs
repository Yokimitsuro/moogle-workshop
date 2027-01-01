//! A small game to test the installer.

mod cleanup;
mod directories;
mod install;
mod interruptions;
mod large;
mod many;
mod missing;
mod safety;
mod scopes;
mod shared;

use crate::disk::{ASSETS_WORKSPACE, TOOLS_WORKSPACE, WORKSPACE};
use crate::installer::*;
use crate::{StagedBuild, StagedChange, TransactionState};
use moogle_domain::{Digest, InstallPath, PatchPlan, TransactionId};
use sha2::{Digest as _, Sha256};
use std::fs;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::Path;

fn relative(path: &str) -> InstallPath {
    InstallPath::new(path).unwrap()
}

fn digest(bytes: &[u8]) -> Digest {
    Digest::new(Sha256::digest(bytes).into())
}

fn keep_going(_: InstallEvent) -> InstallControl {
    InstallControl::Continue
}

fn valid(_: &StagedBuild) -> Result<(), InstallError> {
    Ok(())
}

struct Fixture {
    temp: tempfile::TempDir,
    installation: InstallationId,
}

impl Fixture {
    fn new() -> Self {
        let temp = tempfile::tempdir().unwrap();
        fs::create_dir(temp.path().join("game")).unwrap();
        fs::create_dir(temp.path().join("adapter")).unwrap();
        fs::write(temp.path().join("game/a.bin"), b"original-a").unwrap();
        fs::write(temp.path().join("game/b.bin"), b"original-b").unwrap();
        for (name, bytes) in [
            ("a", b"modified-a"),
            ("b", b"modified-b"),
            ("c", b"modified-c"),
        ] {
            fs::write(temp.path().join(format!("adapter/{name}.bin")), bytes).unwrap();
        }
        Self {
            temp,
            installation: InstallationId::new(),
        }
    }
    fn game(&self) -> PathBuf {
        self.temp.path().join("game")
    }
    fn open(&self) -> FileInstaller {
        FileInstaller::open(&self.game(), self.installation).unwrap()
    }
    fn build(&self) -> (PatchPlan, StagedBuild) {
        build(self.temp.path(), self.installation)
    }
    fn original(&self) {
        assert_eq!(fs::read(self.game().join("a.bin")).unwrap(), b"original-a");
        assert_eq!(fs::read(self.game().join("b.bin")).unwrap(), b"original-b");
        assert!(!self.game().join("c.bin").exists());
        // A crashed copy must never leave temporary files beside game content.
        for entry in fs::read_dir(self.game()).unwrap() {
            let name = entry.unwrap().file_name();
            assert!(
                [
                    "a.bin",
                    "b.bin",
                    WORKSPACE,
                    TOOLS_WORKSPACE,
                    ASSETS_WORKSPACE,
                ]
                .iter()
                .any(|expected| name == *expected)
            );
        }
    }
    fn installed(&self) {
        for name in ["a", "b", "c"] {
            assert_eq!(
                fs::read(self.game().join(format!("{name}.bin"))).unwrap(),
                format!("modified-{name}").as_bytes()
            );
        }
    }
}

fn build(base: &Path, installation: InstallationId) -> (PatchPlan, StagedBuild) {
    let plan = PatchPlan::new(installation, vec![]).unwrap();
    let changes = ["a", "b", "c"]
        .iter()
        .map(|name| StagedChange {
            destination: relative(&format!("{name}.bin")),
            staged_path: relative(&format!("{name}.bin")),
            new_digest: digest(format!("modified-{name}").as_bytes()),
            original_digest: (*name != "c").then(|| digest(format!("original-{name}").as_bytes())),
        })
        .collect();
    let build = StagedBuild {
        plan_id: plan.id(),
        staging_root: base.join("adapter"),
        changes,
    };
    (plan, build)
}
