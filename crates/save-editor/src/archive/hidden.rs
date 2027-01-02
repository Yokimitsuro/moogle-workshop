//! Some computers also hide the name and the dates of the first save of a list, with another key.
//! It can be read again, because the names of a game are alike.

use crate::bytes::part;
use crate::names::{self, UNKNOWN};

/// How much of the name is hidden. The key starts again in the last two.
const LENGTH: usize = 18;
const KEY: usize = 16;

/// The name of the first save, from the ones of the others. What cannot be known is a `?`.
pub(super) fn name<'a>(entry: &[u8], mut others: impl Iterator<Item = &'a str>) -> Option<String> {
    let hidden = part(entry, 0, LENGTH)?;
    let start = others.find_map(names::start)?;
    // After the start goes a number of two digits, and then nothing.
    let digits = start.len()..start.len() + 2;
    let known =
        |at: usize| (!digits.contains(&at)).then(|| *start.as_bytes().get(at).unwrap_or(&0));
    let mut key = [None; KEY];
    for (at, byte) in hidden.iter().enumerate() {
        let Some(letter) = known(at) else { continue };
        let part = &mut key[at % KEY];
        // The same part of the key twice is what says that this is the name.
        if part.is_some_and(|part| part != byte ^ letter) {
            return None;
        }
        *part = Some(byte ^ letter);
    }
    let mut name = start.to_owned();
    for at in digits {
        let digit = match key[at % KEY] {
            Some(key) => char::from(hidden.get(at)? ^ key),
            None => UNKNOWN,
        };
        (digit == UNKNOWN || digit.is_ascii_digit()).then_some(())?;
        name.push(digit);
    }
    Some(name)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SECRET: &[u8; KEY] = b"another 16 bytes";

    fn hide(name: &str) -> Vec<u8> {
        let mut entry = name.as_bytes().to_vec();
        entry.resize(0x158, 0);
        for (byte, key) in entry[..LENGTH].iter_mut().zip(SECRET.iter().cycle()) {
            *byte ^= key;
        }
        entry
    }

    #[test]
    fn the_name_comes_from_the_ones_of_the_others() {
        let found = |hidden: &str, other| name(&hide(hidden), [other].into_iter());
        let bbs = found("XB1-BBS-07", "XB1-BBS-SYS");
        assert_eq!(bbs.as_deref(), Some("XB1-BBS-??"));
        // This one is so long that the key repeats in its last digit.
        let kh2 = found("BISLPM-66675FM-04", "BISLPM-66675FM-SYS");
        assert_eq!(kh2.as_deref(), Some("BISLPM-66675FM-?4"));
    }

    #[test]
    fn what_is_not_a_hidden_name_is_left_alone() {
        let others = || ["-01/system.bin", "XB1-BBS-02"].into_iter();
        assert_eq!(name(&[7; 0x158], others()), None);
        assert_eq!(name(&hide("BISLPM-66675FM-04"), others()), None);
        assert_eq!(name(&hide("XB1-BBS-07"), std::iter::empty()), None);
        assert_eq!(name(b"short", others()), None);
    }
}
