//! The letters of the European versions.

/// The number of the first letter, and the letters that follow it.
const LETTERS: &[(u8, &str)] = &[
    (0x01, " \n"),
    (0x2b, "+−ₓABCDEFGHIJKLMNOPQRSTUVWXYZ!?%/※、。.,;:…-–〜"),
    (0x5a, "()「」『』“”[]<>"),
    (0x68, "⤷♩⇾⇽◯✕"),
    (0x7f, "αβγ⭑⭒"),
    (0x86, "&#®▴▾▸◂°"),
    (
        0x90,
        "0123456789abcdefghijklmnopqrstuvwxyzŒœßàáâäèéêëìíîïñòóôöùúûüº—»«ÀÁÂÄÈÉÊËÌÍÎÏÑÒÓÔÖÙÚÛÜ¡¿Çç‛’`´\"'★☆■□▲△●○♪♫→←↑↓・❤",
    ),
];

/// Roman numerals are only one letter, and they are written as `{XIII}`.
const NUMERALS: &[(u8, &[&str])] = &[
    (
        0x74,
        &[
            "I", "II", "III", "IV", "V", "VI", "VII", "VIII", "IX", "X", "XIII",
        ],
    ),
    (0x84, &["XI", "XII"]),
];

pub(crate) fn encode_numeral(name: &str) -> Option<u8> {
    NUMERALS.iter().find_map(|(first, names)| {
        let position = names.iter().position(|numeral| *numeral == name)?;
        Some(first + position as u8)
    })
}

/// Common letters that the game does not have, and the most similar ones that it has.
const SIMILAR: &[(char, char)] = &[
    ('\t', ' '),
    ('\u{a0}', ' '),
    ('„', '“'),
    ('‘', '‛'),
    ('‚', ','),
    ('³', '3'),
    ('_', '–'),
    ('*', '・'),
];

pub(crate) fn encode_character(character: char) -> Option<u8> {
    let character = SIMILAR
        .iter()
        .find(|(letter, _)| *letter == character)
        .map_or(character, |(_, similar)| *similar);
    LETTERS.iter().find_map(|(first, letters)| {
        let position = letters.chars().position(|letter| letter == character)?;
        Some(first + position as u8)
    })
}
