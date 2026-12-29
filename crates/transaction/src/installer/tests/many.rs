//! Profiles with many files, which are read and copied at the same time.

use super::*;
use crate::disk::several::MANY;
use std::collections::BTreeMap;

const FILES: usize = MANY + 16;

struct Pack(Fixture);

impl Pack {
    /// Half of the files take the place of others. The rest are new.
    fn new() -> Self {
        let f = Fixture::new();
        fs::create_dir(f.game().join("textures")).unwrap();
        for index in 0..FILES {
            let new = f.temp.path().join(format!("adapter/{index}.bin"));
            fs::write(new, format!("new {index}")).unwrap();
            if index % 2 == 0 {
                fs::write(Self::file(&f, index), format!("old {index}")).unwrap();
            }
        }
        Self(f)
    }

    fn destination(index: usize) -> String {
        let folder = if index.is_multiple_of(2) {
            "textures".to_owned()
        } else {
            format!("added/{}", index % 5)
        };
        format!("{folder}/{index}.bin")
    }

    fn file(f: &Fixture, index: usize) -> PathBuf {
        f.game().join(Self::destination(index))
    }

    fn build(&self) -> (PatchPlan, StagedBuild) {
        let (plan, mut build) = self.0.build();
        let changes = (0..FILES).map(|index| StagedChange {
            destination: relative(&Self::destination(index)),
            staged_path: relative(&format!("{index}.bin")),
            new_digest: digest(format!("new {index}").as_bytes()),
            original_digest: index
                .is_multiple_of(2)
                .then(|| digest(format!("old {index}").as_bytes())),
        });
        build.changes = changes.collect();
        (plan, build)
    }

    /// Every file of the game, but not the ones of the installer.
    fn files(&self) -> BTreeMap<PathBuf, String> {
        let mut files = BTreeMap::new();
        let mut pending = vec![self.0.game()];
        while let Some(folder) = pending.pop() {
            for entry in fs::read_dir(folder).unwrap() {
                let path = entry.unwrap().path();
                if path.ends_with(WORKSPACE) {
                    continue;
                }
                if path.is_dir() {
                    pending.push(path);
                } else {
                    let text = fs::read_to_string(&path).unwrap();
                    files.insert(path, text);
                }
            }
        }
        files
    }
}

#[test]
fn many_files_are_installed_and_restored() {
    let pack = Pack::new();
    let before = pack.files();
    let (plan, build) = pack.build();
    let mut engine = pack.0.open();
    let mut copied = BTreeMap::new();
    let id = engine
        .install(&plan, &build, valid, &mut |event| {
            if let InstallEvent::Bytes {
                phase: "staging",
                entry,
                completed,
                total,
            } = event
            {
                copied.insert(entry, (completed, total));
            }
            InstallControl::Continue
        })
        .unwrap();
    assert_eq!(copied.len(), FILES);
    assert!(copied.values().all(|(completed, total)| completed == total));
    for index in 0..FILES {
        let text = fs::read_to_string(Pack::file(&pack.0, index)).unwrap();
        assert_eq!(text, format!("new {index}"));
    }
    engine.verify_committed(id, &mut keep_going).unwrap();
    assert!(
        engine
            .inspect_committed(id, &mut keep_going)
            .unwrap()
            .intact
    );
    engine.rollback(id, &mut keep_going).unwrap();
    assert_eq!(pack.files(), before);
    assert!(!pack.0.game().join("added").exists());
}

#[test]
fn a_cancellation_with_many_files_leaves_the_game_as_it_was() {
    let baseline = Pack::new();
    let (plan, build) = baseline.build();
    let mut count = 0;
    baseline
        .0
        .open()
        .install(&plan, &build, valid, &mut |_| {
            count += 1;
            InstallControl::Continue
        })
        .unwrap();
    for stop in (0..count).step_by(count / 24) {
        let pack = Pack::new();
        let before = pack.files();
        let (plan, build) = pack.build();
        let mut engine = pack.0.open();
        let mut seen = 0;
        let result = engine.install(&plan, &build, valid, &mut |_| {
            seen += 1;
            if seen > stop {
                InstallControl::Cancel
            } else {
                InstallControl::Continue
            }
        });
        assert!(
            matches!(result, Err(InstallError::Cancelled)),
            "checkpoint {stop}: {result:?}"
        );
        assert_eq!(pack.files(), before, "checkpoint {stop}");
        let journals = engine.transactions().unwrap();
        assert!(
            journals
                .iter()
                .all(|journal| journal.state() == TransactionState::RolledBack)
        );
    }
}

#[test]
fn one_wrong_file_among_many_stops_everything() {
    let pack = Pack::new();
    let before = pack.files();
    let (plan, mut build) = pack.build();
    build.changes[FILES - 3].new_digest = digest(b"another");
    let result = pack.0.open().install(&plan, &build, valid, &mut keep_going);
    assert!(
        matches!(result, Err(InstallError::Changed(_))),
        "{result:?}"
    );
    assert_eq!(pack.files(), before);

    // Nothing is restored either if somebody has changed a file.
    let (plan, build) = pack.build();
    let mut engine = pack.0.open();
    let id = engine
        .install(&plan, &build, valid, &mut keep_going)
        .unwrap();
    fs::write(Pack::file(&pack.0, 20), "outside").unwrap();
    let changed = pack.files();
    assert!(engine.verify_committed(id, &mut keep_going).is_err());
    assert!(engine.inspect_committed(id, &mut keep_going).is_err());
    assert!(engine.rollback(id, &mut keep_going).is_err());
    assert_eq!(pack.files(), changed);
}
