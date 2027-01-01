//! Large files, which are only read when they can have changed.

use super::*;
use crate::disk::LARGE;
use std::path::PathBuf;

const SIZE: usize = LARGE as usize;

/// A game with a large video, and a mod with another one.
struct Videos {
    f: Fixture,
    build: StagedBuild,
    plan: PatchPlan,
}

impl Videos {
    fn new() -> Self {
        let f = Fixture::new();
        fs::write(f.game().join("a.bin"), vec![1; SIZE]).unwrap();
        fs::write(f.temp.path().join("adapter/a.bin"), vec![2; SIZE]).unwrap();
        let (plan, mut build) = f.build();
        build.changes.truncate(1);
        build.changes[0].original_digest = Some(digest(&vec![1; SIZE]));
        build.changes[0].new_digest = digest(&vec![2; SIZE]);
        Self { f, build, plan }
    }

    fn open(&self) -> FileInstaller {
        let scope = InstallerScope::Videos;
        FileInstaller::open_scoped(&self.f.game(), self.f.installation, scope).unwrap()
    }

    fn install(&self) -> TransactionId {
        let mut installer = self.open();
        let installed = installer.install(&self.plan, &self.build, valid, &mut keep_going);
        installed.unwrap()
    }

    fn video(&self) -> PathBuf {
        self.f.game().join("a.bin")
    }

    fn first_byte(&self) -> u8 {
        fs::read(self.video()).unwrap()[0]
    }
}

/// How many times a large file is read. The ones that are known start at the end.
fn reads(work: impl FnOnce(&mut dyn FnMut(InstallEvent) -> InstallControl)) -> usize {
    let mut reads = 0;
    work(&mut |event| {
        if let InstallEvent::Bytes {
            completed, total, ..
        } = event
        {
            reads += usize::from(completed == 0 && total >= LARGE);
        }
        InstallControl::Continue
    });
    reads
}

#[test]
fn a_large_file_is_only_read_again_when_it_changes() {
    let videos = Videos::new();
    let id = videos.install();
    assert_eq!(videos.first_byte(), 2);
    let verified = reads(|observer| videos.open().verify_committed(id, observer).unwrap());
    assert_eq!(verified, 0);

    // The same size, and another date.
    fs::write(videos.video(), vec![3; SIZE]).unwrap();
    assert!(matches!(
        videos.open().verify_committed(id, &mut keep_going),
        Err(InstallError::Changed(path)) if path.ends_with("a.bin")
    ));
    assert!(videos.open().rollback(id, &mut keep_going).is_err());
    assert_eq!(videos.first_byte(), 3);

    fs::write(videos.video(), vec![2; SIZE]).unwrap();
    let restored = reads(|observer| videos.open().rollback(id, observer).unwrap());
    assert_eq!(restored, 1);
    assert_eq!(videos.first_byte(), 1);
}

#[test]
fn a_large_file_goes_back_without_reading_it() {
    let videos = Videos::new();
    let id = videos.install();
    let restored = reads(|observer| videos.open().rollback(id, observer).unwrap());
    assert_eq!(restored, 0);
    assert_eq!(videos.first_byte(), 1);
}

#[test]
fn a_file_that_the_game_already_has_stays() {
    let mut videos = Videos::new();
    videos.build.changes[0].new_digest = digest(&vec![1; SIZE]);
    fs::remove_file(videos.f.temp.path().join("adapter/a.bin")).unwrap();
    let id = videos.install();
    assert_eq!(videos.first_byte(), 1);
    videos.open().verify_committed(id, &mut keep_going).unwrap();
    // It is still kept, so it can come back.
    fs::remove_file(videos.video()).unwrap();
    videos.open().rollback(id, &mut keep_going).unwrap();
    assert_eq!(videos.first_byte(), 1);
}

#[test]
fn a_prepared_file_cannot_be_missing() {
    let videos = Videos::new();
    fs::remove_file(videos.f.temp.path().join("adapter/a.bin")).unwrap();
    let mut installer = videos.open();
    let installed = installer.install(&videos.plan, &videos.build, valid, &mut keep_going);
    assert!(installed.is_err());
    assert_eq!(videos.first_byte(), 1);
}

#[test]
fn the_videos_do_not_block_the_other_files() {
    let videos = Videos::new();
    videos.install();
    let mut profiles = videos.f.open();
    let (plan, mut build) = videos.f.build();
    build.changes.remove(0);
    let id = profiles
        .install(&plan, &build, valid, &mut keep_going)
        .unwrap();
    profiles.rollback(id, &mut keep_going).unwrap();
    assert_eq!(videos.first_byte(), 2);
}
