//! MessagePack, which is how this game writes everything: each value says first what it is and how
//! long it is.

use std::ops::Range;

use crate::bytes::part;

/// A value of the save, by the place where it starts.
#[derive(Debug, Clone, Copy)]
pub(super) struct Value<'a> {
    data: &'a [u8],
    at: usize,
}

/// What a value says of itself.
struct Kind {
    /// What it takes before the next value, that can be one of its own.
    length: usize,
    /// How many values it has inside. A name and what it means are two.
    inside: usize,
}

/// A number of one to eight bytes, with the largest part first.
fn big(data: &[u8], at: usize, length: usize) -> Option<u64> {
    let bytes = part(data, at, length)?.iter();
    Some(bytes.fold(0, |number, byte| number << 8 | u64::from(*byte)))
}

impl<'a> Value<'a> {
    /// All of it. `None` when there is something else.
    pub(super) fn whole(data: &'a [u8]) -> Option<Self> {
        let value = Self { data, at: 0 };
        (value.pairs().is_some() && value.end()? == data.len()).then_some(value)
    }

    fn kind(self) -> Option<Kind> {
        let Self { data, at } = self;
        let first = *data.get(at)?;
        let size = |length| usize::try_from(big(data, at + 1, length)?).ok();
        let alone = |length| Some(Kind { length, inside: 0 });
        let full = |length, inside| Some(Kind { length, inside });
        match first {
            0x00..=0x7F | 0xC0 | 0xC2 | 0xC3 | 0xE0..=0xFF => alone(1),
            0x80..=0x8F => full(1, usize::from(first & 0x0F) * 2),
            0x90..=0x9F => full(1, usize::from(first & 0x0F)),
            0xA0..=0xBF => alone(1 + usize::from(first & 0x1F)),
            0xC4 | 0xD9 => alone(2 + size(1)?),
            0xC5 | 0xDA => alone(3 + size(2)?),
            0xC6 | 0xDB => alone(size(4)?.checked_add(5)?),
            0xCC | 0xD0 => alone(2),
            0xCD | 0xD1 | 0xD4 => alone(3),
            0xD5 => alone(4),
            0xCA | 0xCE | 0xD2 => alone(5),
            0xD6 => alone(6),
            0xCB | 0xCF | 0xD3 => alone(9),
            0xD7 => alone(10),
            0xD8 => alone(18),
            0xDC => full(3, size(2)?),
            0xDD => full(5, size(4)?),
            0xDE => full(3, size(2)? * 2),
            0xDF => full(5, size(4)?.checked_mul(2)?),
            0xC7 => alone(3 + size(1)?),
            0xC8 => alone(4 + size(2)?),
            0xC9 => alone(size(4)?.checked_add(6)?),
            0xC1 => None,
        }
    }

    /// Where the next one starts.
    fn end(self) -> Option<usize> {
        let (mut at, mut left) = (self.at, 1_usize);
        while left > 0 {
            let kind = Self { at, ..self }.kind()?;
            at = at.checked_add(kind.length)?;
            left = (left - 1).checked_add(kind.inside)?;
        }
        (at <= self.data.len()).then_some(at)
    }

    pub(super) fn place(self) -> Option<Range<usize>> {
        Some(self.at..self.end()?)
    }

    /// How many names it has, when its values have one.
    fn pairs(self) -> Option<usize> {
        let first = self.data.get(self.at)?;
        let has_names = matches!(first, 0x80..=0x8F | 0xDE | 0xDF);
        Some(self.kind().filter(|_| has_names)?.inside / 2)
    }

    fn find(self, is_it: impl Fn(Self) -> bool) -> Option<Self> {
        let pairs = self.pairs()?;
        let mut at = self.at + self.kind()?.length;
        for _ in 0..pairs {
            let name = Self { at, ..self };
            let value = Self {
                at: name.end()?,
                ..self
            };
            if is_it(name) {
                return Some(value);
            }
            at = value.end()?;
        }
        None
    }

    pub(super) fn get(self, name: &str) -> Option<Self> {
        self.find(|it| it.text() == Some(name))
    }

    pub(super) fn get_number(self, number: u32) -> Option<Self> {
        self.find(|it| it.number() == Some(number))
    }

    /// The names that are this short do not say their length apart.
    fn text(self) -> Option<&'a str> {
        let first = *self.data.get(self.at)?;
        let length = match first {
            0xA0..=0xBF => usize::from(first & 0x1F),
            _ => return None,
        };
        std::str::from_utf8(part(self.data, self.at + 1, length)?).ok()
    }

    /// `None` when it is not one, or is below zero.
    pub(super) fn number(self) -> Option<u32> {
        let first = *self.data.get(self.at)?;
        let length = match first {
            0x00..=0x7F => return Some(u32::from(first)),
            0xCC => 1,
            0xCD => 2,
            0xCE => 4,
            0xCF => 8,
            _ => return None,
        };
        u32::try_from(big(self.data, self.at + 1, length)?).ok()
    }

    pub(super) fn decimal(self) -> Option<f64> {
        let is_one = self.data.get(self.at) == Some(&0xCB);
        is_one.then_some(f64::from_bits(big(self.data, self.at + 1, 8)?))
    }
}

/// A number in the fewest bytes, like the game.
pub(super) fn number(value: u32) -> Vec<u8> {
    let bytes = value.to_be_bytes();
    match value {
        0..=0x7F => bytes[3..].to_vec(),
        0x80..=0xFF => [&[0xCC], &bytes[3..]].concat(),
        0x100..=0xFFFF => [&[0xCD], &bytes[2..]].concat(),
        _ => [&[0xCE], &bytes[..]].concat(),
    }
}

pub(super) const YES: u8 = 0xC3;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_number_is_the_same_after_writing_it() {
        for value in [0, 1, 0x7F, 0x80, 0xFF, 0x100, 0xFFFF, 0x1_0000, u32::MAX] {
            let data = number(value);
            let value_of = Value { data: &data, at: 0 };
            assert_eq!(value_of.number(), Some(value));
            assert_eq!(value_of.end(), Some(data.len()));
        }
    }

    #[test]
    fn a_value_is_found_by_its_name() {
        // {"a": [1, "xy"], 300: {"b": 2.5}}
        let data = b"\x82\xA1a\x92\x01\xA2xy\xCD\x01\x2C\x81\xA1b\xCB\x40\x04\0\0\0\0\0\0";
        let all = Value::whole(data).unwrap();
        assert_eq!(all.get("a").unwrap().place(), Some(3..8));
        let inside = all.get_number(300).unwrap();
        assert_eq!(inside.get("b").unwrap().decimal(), Some(2.5));
        assert!(all.get("b").is_none());
        for cut in 0..data.len() {
            assert!(Value::whole(&data[..cut]).is_none());
        }
        assert!(Value::whole(b"\x01").is_none());
        // It says that it has more things than there can be.
        assert!(Value::whole(b"\xDF\xFF\xFF\xFF\xFF\x01").is_none());
    }
}
