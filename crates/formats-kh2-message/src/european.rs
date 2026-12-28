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
        "0123456789abcdefghijklmnopqrstuvwxyzÆæßàáâäèéêëìíîïñòóôöùúûüº—»«ÀÁÂÄÈÉÊËÌÍÎÏÑÒÓÔÖÙÚÛÜ¡¿Çç‛’`´\"'★☆■□▲△●○♪♫→←↑↓・❤",
    ),
];

pub(crate) fn encode_character(character: char) -> Option<u8> {
    LETTERS.iter().find_map(|(first, letters)| {
        let position = letters.chars().position(|letter| letter == character)?;
        Some(first + position as u8)
    })
}
