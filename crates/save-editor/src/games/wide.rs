//! The letters of our alphabet as the games of Japan write them: each one has two bytes, in Shift JIS.

pub(super) fn read(name: &[u8]) -> Option<String> {
    let (letters, rest) = name.as_chunks();
    let letters = letters.iter().map(|letter| letter_of(*letter));
    rest.is_empty().then(|| letters.collect()).flatten()
}

/// None when it has a letter that is not known.
pub(super) fn write(name: &str) -> Option<Vec<u8>> {
    let mut bytes = Vec::new();
    for letter in name.chars() {
        let mut pairs = [0x81, 0x82].into_iter().flat_map(|first| {
            let pair = move |second| [first, second];
            (0x40..=0x9A).map(pair)
        });
        bytes.extend(pairs.find(|pair| letter_of(*pair) == Some(letter))?);
    }
    Some(bytes)
}

/// Whether a name has letters that only the games of Japan have.
pub(super) fn are_japanese(name: &[u8]) -> bool {
    let (letters, _) = name.as_chunks();
    letters
        .iter()
        .any(|letter| matches!(letter, [0x82, 0x9F..=0xFF] | [0x83..=0x9F | 0xE0..=0xEF, _]))
}

pub(super) fn letter_of(letter: [u8; 2]) -> Option<char> {
    Some(match letter {
        [0x81, byte] => sign_of(byte)?,
        [0x82, byte @ 0x4F..=0x58] => char::from(byte - 0x4F + b'0'),
        [0x82, byte @ 0x60..=0x79] => char::from(byte - 0x60 + b'A'),
        [0x82, byte @ 0x81..=0x9A] => char::from(byte - 0x81 + b'a'),
        _ => return None,
    })
}

fn sign_of(byte: u8) -> Option<char> {
    Some(match byte {
        0x40 => ' ',
        0x43 => ',',
        0x44 => '.',
        0x46 => ':',
        0x47 => ';',
        0x48 => '?',
        0x49 => '!',
        0x5E => '/',
        0x66 => '\'',
        0x69 => '(',
        0x6A => ')',
        0x7B => '+',
        0x7C => '-',
        0x81 => '=',
        0x93 => '%',
        0x94 => '#',
        0x95 => '&',
        0x96 => '*',
        0x97 => '@',
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn letters_numbers_and_signs_come_back_the_same() {
        let name = "Az 09 !?-.'&";
        let bytes = write(name).unwrap();
        assert_eq!(bytes.len(), name.len() * 2);
        assert_eq!(read(&bytes).as_deref(), Some(name));
        // `あ`, and half a letter.
        assert_eq!(read(b"\x82\xA0"), None);
        assert_eq!(read(b"\x82"), None);
        assert_eq!(write("~"), None);
    }
}
