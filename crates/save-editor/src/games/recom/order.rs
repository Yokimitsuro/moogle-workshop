//! PlayStation 3 writes the numbers of this game from the other end. What is not in these lists is
//! text, or numbers of only one byte, and is the same everywhere.

use super::{CHECK, LENGTH, ReCom, VERSION, check};
use crate::bytes::{part, put};
use crate::games::Game as _;

/// Where some numbers start, how many bytes each one has, and how many there are.
type Numbers = (usize, usize, usize);

const NUMBERS: [Numbers; 14] = [
    (0x0, 4, 4),
    (0x14, 4, 2),
    (0x20, 4, 0x100),
    (0x4A0, 4, 0x20),
    (0x1D98, 2, 20),
    (0x1F52, 2, 33),
    (0x1F94, 2, 8),
    (0x1FA4, 4, 4),
    (0x1FB8, 4, 3),
    // The cards of each deck.
    (0x2460, 2, 594),
    (0x2D38, 4, 10),
    (0x2F54, 2, 70),
    (0x2FE0, 4, 5),
    (0x3628, 2, 1),
];

const FLOORS: usize = 34;
const FIRST_FLOOR: usize = 0x528;
const FLOOR: usize = 0xB8;
/// The ones of a floor, from where it starts.
const IN_A_FLOOR: [Numbers; 4] = [(0, 2, 2), (0x68, 2, 1), (0xAA, 2, 2), (0xB4, 4, 1)];

fn numbers() -> impl Iterator<Item = Numbers> {
    let floors = (0..FLOORS).map(|floor| FIRST_FLOOR + floor * FLOOR);
    let of_floors = floors.flat_map(|floor| {
        let numbers = IN_A_FLOOR.into_iter();
        numbers.map(move |(at, length, count)| (floor + at, length, count))
    });
    NUMBERS.into_iter().chain(of_floors)
}

/// Doing it twice leaves everything as it was.
fn turn(data: &[u8]) -> Option<Vec<u8>> {
    let mut data = data.to_vec();
    for (at, length, count) in numbers() {
        let numbers = data.get_mut(at..at + length * count)?;
        numbers.chunks_exact_mut(length).for_each(<[u8]>::reverse);
    }
    Some(data)
}

/// The same save as the other consoles have it. `None` when it is not of a PlayStation 3, or is
/// damaged.
pub(crate) fn from_playstation_3(data: &[u8]) -> Option<Vec<u8>> {
    let is_of_it = data.len() == LENGTH && data.starts_with(&VERSION.to_be_bytes());
    if !is_of_it || part(data, CHECK, 4)? != check(data)?.to_be_bytes() {
        return None;
    }
    let mut data = turn(data)?;
    ReCom.seal(&mut data).map(|()| data)
}

pub(crate) fn to_playstation_3(data: &[u8]) -> Option<Vec<u8>> {
    let mut data = turn(data)?;
    let check = check(&data)?;
    put(&mut data, CHECK, &check.to_be_bytes()).map(|()| data)
}
