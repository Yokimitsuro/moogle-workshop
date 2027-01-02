//! The names of the slots. All of them end with their number, such as `BISLPM-66675FM-04`.

/// What the settings of a game have instead of a number.
const SETTINGS: &str = "SYS";
/// What goes in the place of a digit that nobody can read.
pub(crate) const UNKNOWN: char = '?';

fn file(path: &str) -> &str {
    path.rsplit_once('/').map_or(path, |(_, name)| name)
}

fn folder(path: &str) -> Option<&str> {
    path.rsplit_once('/').map(|(folder, _)| folder)
}

fn two_digits(text: &str) -> Option<u16> {
    let (start, number) = text.split_at_checked(text.len().checked_sub(2)?)?;
    let is_number = start.ends_with('-') && number.bytes().all(|byte| byte.is_ascii_digit());
    is_number.then(|| number.parse().ok()).flatten()
}

pub(crate) fn number(path: &str) -> Option<u16> {
    two_digits(file(path))
}

/// Some games have a file for each slot, such as `KHIII_slot7.bin`, `slot7.z` on a Nintendo Switch 2, or
/// `slot04.sav` in Days for PC.
pub(crate) fn number_of_file(path: &str) -> Option<u16> {
    let (path, end) = path.rsplit_once('.')?;
    let (_, number) = path.rsplit_once("slot")?;
    let is_save = ["bin", "sav", "z"].contains(&end);
    is_save.then(|| number.parse().ok())?
}

/// Whether this is the small file of a slot of KH1. On a memory card they are in the same folder;
/// on a computer, the folder only has the number.
pub(crate) fn go_together(slot: &str, preview: &str) -> bool {
    match (folder(slot), folder(preview)) {
        (Some(one), Some(other)) => {
            // On a PlayStation 3, all the slots can be in one folder.
            let other_number = number(preview);
            one == other && (other_number.is_none() || number(slot) == other_number)
        }
        (None, other) => {
            let other = two_digits(file(preview)).or_else(|| two_digits(other?));
            other.is_some() && number(slot) == other
        }
        (Some(_), None) => false,
    }
}

/// Whether the number of a name can be the one of `hidden`, of which one digit is known.
pub(crate) fn can_be(name: &str, hidden: &str) -> bool {
    let mut letters = name.chars().zip(hidden.chars());
    name.len() == hidden.len() && letters.all(|(one, other)| one == other || other == UNKNOWN)
}

/// Whether nothing of the number can be known.
pub(crate) fn is_unknown(name: &str) -> bool {
    name.chars().rev().take(2).all(|letter| letter == UNKNOWN)
}

/// How many the clock of KH1 counts in a second. The televisions of Europe had fewer, and their saves
/// have a name such as `BESCES-50971-01`.
pub(crate) fn frames(slot: &str) -> u32 {
    if file(slot).starts_with("BES") {
        50
    } else {
        60
    }
}

/// How a computer calls the small file of a slot of KH1.
pub(crate) fn preview(slot: &str) -> String {
    let number = slot.rsplit('-').next().unwrap_or_default();
    format!("-{number}/system.bin")
}

/// What all the slots have before their number.
pub(crate) fn start(name: &str) -> Option<&str> {
    let (start, end) = name.split_at_checked(name.rfind('-')? + 1)?;
    (start.len() > 1 && (end == SETTINGS || two_digits(name).is_some())).then_some(start)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_number_is_at_the_end_of_the_name() {
        assert_eq!(number("BISLPS-25198-07"), Some(7));
        assert_eq!(number("BLUS31460-BISLPM66675FM/USR-12"), Some(12));
        for other in [
            "SDDATA.BIN",
            "-07/system.bin",
            "XB1-BBS-SYS",
            "USR-123",
            "7",
        ] {
            assert_eq!(number(other), None, "{other}");
        }
    }

    #[test]
    fn a_file_for_each_slot_also_has_its_number() {
        assert_eq!(number_of_file("data/KHIII_slot12.bin"), Some(12));
        assert_eq!(number_of_file("slot0.bin"), Some(0));
        assert_eq!(number_of_file("data/slot1.z"), Some(1));
        assert_eq!(number_of_file("slots/slot04.sav"), Some(4));
        for other in ["KHIII_system.bin", "slot.bin", "slot1.bak"] {
            assert_eq!(number_of_file(other), None, "{other}");
        }
    }

    #[test]
    fn each_slot_of_kh1_finds_its_small_file() {
        assert!(go_together("BISLPS-25198-01", "-01/system.bin"));
        assert!(!go_together("BISLPS-25198-01", "-02/system.bin"));
        assert!(go_together("USR-01", "SYS-01"));
        let inside = |name| format!("BISLPS-25198-01/{name}");
        assert!(go_together(
            &inside("BISLPS-25198-01"),
            &inside("system.bin")
        ));
        assert!(!go_together(&inside("x-01"), "BASLUS-20370-01/system.bin"));
        assert!(!go_together("SDDATA.BIN", "system.bin"));
        // The folder of a PlayStation 3, when the player opens the one that has it.
        assert!(go_together("SAVE/USR-02", "SAVE/SYS-02"));
        assert!(!go_together("SAVE/USR-02", "SAVE/SYS-01"));
        assert_eq!(preview("BISLPS-25198-01"), "-01/system.bin");
    }

    #[test]
    fn a_hidden_number_can_be_any_with_its_known_digit() {
        assert!(can_be("XB1-BBS-04", "XB1-BBS-?4") && can_be("XB1-BBS-14", "XB1-BBS-?4"));
        assert!(!can_be("XB1-BBS-03", "XB1-BBS-?4") && !can_be("XB1-BBS-04", "XB1-BBS-4"));
        assert!(is_unknown("XB1-BBS-??") && !is_unknown("XB1-BBS-?4"));
    }

    #[test]
    fn the_start_of_the_names_comes_from_the_ones_that_are_there() {
        assert_eq!(start("BISLPM-66675FM-SYS"), Some("BISLPM-66675FM-"));
        assert_eq!(start("XB1-BBS-04"), Some("XB1-BBS-"));
        assert_eq!(start("-01/system.bin"), None);
        assert_eq!(start("-01"), None);
        assert_eq!(start("other"), None);
    }
}
