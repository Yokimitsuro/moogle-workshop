//! The first save of some lists, whose name cannot be read.

use std::fs;

use super::samples::{DATE, computer_with_hidden, slot};
use crate::kind::Kind;
use crate::{Backups, Changes, SaveFile, Target};

const HIDDEN: &str = "XB1-BBS-??";

#[test]
fn the_first_save_can_be_used_and_its_name_is_left_as_it_is() {
    let folder = tempfile::tempdir().unwrap();
    let backups = Backups::new(folder.path().join("copies"));
    let path = folder.path().join("KHBbSFM_WW.png");
    let data = slot(Kind::Bbs);
    let files: [(&str, &[u8]); 3] = [
        ("XB1-BBS-01", &data),
        ("XB1-BBS-SYS", b"settings"),
        ("XB1-BBS-03", &data),
    ];
    let before = computer_with_hidden(Kind::Bbs, &files);
    fs::write(&path, &before).unwrap();

    let mut file = SaveFile::open(&path).unwrap();
    let names: Vec<_> = file.slots().into_iter().map(|slot| slot.name).collect();
    assert_eq!(names, ["XB1-BBS-03", HIDDEN]);
    let hidden = file.slots().pop().unwrap();
    assert_eq!(hidden.number, None);
    let changes = Changes::from([("munny".to_owned(), 4321)]);
    file.change(HIDDEN, &changes, DATE + 9).unwrap();
    // It may be the first one, so that number is not used.
    let target = Target::New;
    let name = file.copy_inside(HIDDEN, &target, DATE).unwrap();
    assert_eq!(name, "XB1-BBS-02");
    file.save(&backups).unwrap();

    let after = fs::read(&path).unwrap();
    let entry = 41 + 0x10;
    assert_eq!(after[entry..entry + 0xF0], before[entry..entry + 0xF0]);
    let file = SaveFile::open(&path).unwrap();
    let slots = file.slots();
    assert_eq!(slots.len(), 3);
    assert!(slots.iter().any(|slot| slot.name == HIDDEN));
    let rich = slots.iter().filter(|slot| slot.summary.munny == Some(4321));
    assert_eq!(rich.count(), 2);
}
