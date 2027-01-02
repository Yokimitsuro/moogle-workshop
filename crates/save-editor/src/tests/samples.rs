//! Makes saves, and the files where each console keeps them.

use flate2::{Compression, write::ZlibEncoder};
use md5::{Digest as _, Md5};
use std::io::Write as _;

use crate::bytes::{crc32, put};
use crate::games::ds::{DAYS, RECODED};
use crate::kind::Kind;
use crate::lock::{KH02, KH3, Lock};

pub(super) const DATE: i64 = 1_700_000_000;
/// The same one, as the games made with Unreal write it.
const TICKS: i64 = (DATE + 62_135_596_800) * 10_000_000;

/// A save that the game would take, with a different number in every few bytes.
pub(super) fn slot(kind: Kind) -> Vec<u8> {
    let game = kind.game();
    let mut data: Vec<u8> = (0..game.length()).map(|at| (at / 7 % 251) as u8).collect();
    let start: &[u8] = match kind {
        Kind::Kh1 => &[5, 0, 0, 0],
        Kind::Kh1First => &[4, 0, 0, 0],
        Kind::Com | Kind::ComRiku => b"KHCOM",
        Kind::ReCom => &[7, 0, 0, 0, 0, 0, 0, 0, 0x20, 0x36, 0, 0, 0, 0, 0, 0],
        Kind::Kh2 => b"KH2J\x3A\0\0\0",
        Kind::Kh2First => b"KH2U\x2D\0\0\0",
        Kind::Kh2Japan => b"KH2J\x2A\0\0\0",
        Kind::Bbs => b"BBSD\x1D\0\0\0\x50\x1E\x01\0",
        Kind::BbsFirst => b"BBSD\x1C\0\0\0\x40\x1B\x01\0",
        Kind::Ddd => b"SOMD\x14",
        Kind::Ddd3ds => b"SOMD\x10",
        Kind::Kh02 => &[5, 0, 0, 0, 1],
        Kind::Kh3 => b"S@vE\xD8\xF4\x94\0",
        Kind::Days => &DAYS.mark,
        Kind::Recoded => &RECODED.mark,
        Kind::Melody => unreachable!("it has its own samples"),
    };
    put(&mut data, 0, start).unwrap();
    match kind {
        Kind::Kh02 => put(&mut data, 0x28, &TICKS.to_le_bytes()).unwrap(),
        Kind::Kh3 => {
            put(&mut data, 0x58, &TICKS.to_le_bytes()).unwrap();
            put(&mut data, 0xBBA0, b"/Game/Levels/he/he_01/he_01\0").unwrap();
        }
        _ => {}
    }
    if kind.kh1().is_some() {
        data[0x2040..0x2044].copy_from_slice(&[3, 0, 0, 0]);
    }
    game.seal(&mut data).unwrap();
    data
}

/// The small file of a slot of KH1, that says that the player is in `Capilla`.
pub(super) fn preview(slot: &[u8]) -> Vec<u8> {
    preview_of(Kind::Kh1, slot)
}

pub(super) fn preview_of(kind: Kind, slot: &[u8]) -> Vec<u8> {
    let mut data = vec![0xCC; 0x400];
    data[..0x80].fill(0);
    put(&mut data, 0, b"KHSQ").unwrap();
    put(&mut data, 0x10, &(3600_u32 * 60).to_le_bytes()).unwrap();
    put(&mut data, 0x14, b"\x2D\x45\x54\x4D\x50\x50\x45").unwrap();
    let game = kind.kh1().unwrap();
    game.update_preview(&mut data, slot).unwrap();
    data
}

type Files<'a> = &'a [(&'a str, &'a [u8])];

fn table(kind: Kind, mark: usize, entry: usize, files: Files) -> Vec<u8> {
    let count = if kind == Kind::Kh1 { 200 } else { 100 };
    let room = kind.game().room().unwrap();
    let length = (mark + count * (entry + room)).next_multiple_of(0x400);
    let mut list = vec![0; length];
    for (index, (name, data)) in files.iter().enumerate() {
        let at = mark + index * entry;
        put(&mut list, at, name.as_bytes()).unwrap();
        put(&mut list, at + 0x40, &DATE.to_le_bytes()).unwrap();
        put(&mut list, at + 0x48, &DATE.to_le_bytes()).unwrap();
        put(&mut list, at + 0x50, &(data.len() as u32).to_le_bytes()).unwrap();
        let start = mark + count * entry + index * room;
        put(&mut list, start, data).unwrap();
    }
    list
}

fn hide(bytes: &mut [u8], key: &[u8; 16]) {
    for (byte, key) in bytes.iter_mut().zip(key.iter().cycle()) {
        *byte ^= key;
    }
}

/// The picture that a game has on a computer.
pub(super) fn computer(kind: Kind, files: Files) -> Vec<u8> {
    computer_of(b"this is a person", kind, files)
}

/// The one of a person. Each one also has a different key.
pub(super) fn computer_of(person: &[u8; 16], kind: Kind, files: Files) -> Vec<u8> {
    let mut list = table(kind, 0x10, 0x158, files);
    list[..0x10].copy_from_slice(person);
    hide(&mut list[0x10..0x100], &person.map(|byte| byte ^ 0x5A));
    picture(&list)
}

/// The same when the first file has its name and its dates hidden.
pub(super) fn computer_with_hidden(kind: Kind, files: Files) -> Vec<u8> {
    let mut list = table(kind, 0x10, 0x158, files);
    for part in [0x10..0x22, 0x50..0x5E] {
        hide(&mut list[part], b"another 16 bytes");
    }
    hide(&mut list[0x10..0x100], b"a key of 16 byte");
    picture(&list)
}

/// What the Microsoft Store keeps of a game.
pub(super) fn microsoft(kind: Kind, files: Files) -> Vec<u8> {
    let mut list = table(kind, 0, 0x158, files);
    if kind == Kind::Kh1 {
        let mut encoder = ZlibEncoder::new(vec![0; 16], Compression::fast());
        encoder.write_all(&list).unwrap();
        list = encoder.finish().unwrap();
        let length = list.len() as u32 - 16;
        put(&mut list, 0, &length.to_le_bytes()).unwrap();
        list.resize(0x100_0000 - 16, 0);
    }
    [&Md5::digest(&list)[..], &list].concat()
}

/// The saves of 0.2 on a console, by their place.
pub(super) fn numbered(saves: &[(usize, &[u8])]) -> Vec<u8> {
    let mut all = vec![0; 0xB0 + 100 * 0x3B40];
    put(&mut all, 0, b"SAVE\x01\0\0\0").unwrap();
    for (place, data) in saves {
        put(&mut all, 0xB0 + place * 0x3B40, data).unwrap();
    }
    all
}

/// The same on a computer. The game adds a number to the one of the account.
pub(super) fn numbered_of(account: &str, saves: &[(usize, &[u8])]) -> Vec<u8> {
    picture(&Lock::new(&KH02, &format!("{account}1")).close(&numbered(saves)))
}

/// A save of KH III on a computer.
pub(super) fn kh3_of(account: &str, data: &[u8]) -> Vec<u8> {
    Lock::new(&KH3, account).close(data)
}

fn picture(list: &[u8]) -> Vec<u8> {
    let mut picture = b"\x89PNG\r\n\x1a\n".to_vec();
    let parts: [(&[u8], &[u8]); 4] = [
        (b"IHDR", &[1; 13]),
        (b"sqEX", list),
        (b"IDAT", &[2; 99]),
        (b"IEND", &[]),
    ];
    for (name, data) in parts {
        picture.extend((data.len() as u32).to_be_bytes());
        picture.extend(name);
        picture.extend(data);
        picture.extend(crc32(&[name, data]).to_be_bytes());
    }
    picture
}

pub(super) fn playstation_4(kind: Kind, files: Files) -> Vec<u8> {
    table(kind, 0, 0x58, files)
}

/// What a memory card says of a file or a folder.
fn entry(mode: u16, length: usize, piece: usize, name: &str) -> Vec<u8> {
    let mut entry = vec![0; 0x200];
    put(&mut entry, 0, &mode.to_le_bytes()).unwrap();
    put(&mut entry, 4, &(length as u32).to_le_bytes()).unwrap();
    put(&mut entry, 16, &(piece as u32).to_le_bytes()).unwrap();
    put(&mut entry, 0x40, name.as_bytes()).unwrap();
    entry
}

const FOLDER: u16 = 0x8427;
const FILE: u16 = 0x8497;

pub(super) fn psu(folder: &str, files: Files) -> Vec<u8> {
    let count = files.len() + 2;
    let mut bytes = entry(FOLDER, count, 0, folder);
    bytes.extend(entry(FOLDER, 0, 0, "."));
    bytes.extend(entry(FOLDER, 0, 0, ".."));
    for (name, data) in files {
        bytes.extend(entry(FILE, data.len(), 0, name));
        bytes.extend(*data);
        bytes.resize(bytes.len().next_multiple_of(0x400), 0xFF);
    }
    bytes
}

pub(super) fn psv(files: Files) -> Vec<u8> {
    let mut bytes = vec![0; 0xA0 + files.len() * 0x3C];
    put(&mut bytes, 0, b"\0VSP").unwrap();
    put(&mut bytes, 0x3C, &2_u32.to_le_bytes()).unwrap();
    put(&mut bytes, 0x64, &(files.len() as u32).to_le_bytes()).unwrap();
    for (index, (name, data)) in files.iter().enumerate() {
        let (at, start) = (0xA0 + index * 0x3C, bytes.len() as u32);
        put(&mut bytes, at + 0x10, &(data.len() as u32).to_le_bytes()).unwrap();
        put(&mut bytes, at + 0x18, name.as_bytes()).unwrap();
        put(&mut bytes, at + 0x38, &start.to_le_bytes()).unwrap();
        bytes.extend(*data);
    }
    bytes
}

const PIECES: usize = 8192;
const FIRST: usize = 41;

/// A memory card of 8 MB. `files` are `folder/name`, and each one has a folder for itself.
pub(super) fn card(with_checks: bool, files: Files) -> Vec<u8> {
    let mut disk = vec![0; PIECES * 0x400];
    put(&mut disk, 0, b"Sony PS2 Memory Card Format 1.2.0.0").unwrap();
    put(&mut disk, 40, &[0, 2, 2, 0, 16, 0]).unwrap();
    for (at, number) in [(48, PIECES), (52, FIRST), (56, 8135), (60, 0), (80, 8)] {
        put(&mut disk, at, &(number as u32).to_le_bytes()).unwrap();
    }
    for table in 0..32_u32 {
        let at = 8 * 0x400 + table as usize * 4;
        put(&mut disk, at, &(table + 9).to_le_bytes()).unwrap();
    }
    // Every other piece belongs to nobody, so a file is never in one go.
    let mut next = 0;
    let mut write = |data: &[u8]| {
        let first = next;
        let pieces = data.len().div_ceil(0x400);
        for (index, piece) in data.chunks(0x400).enumerate() {
            let after = if index + 1 == pieces {
                u32::MAX
            } else {
                (next as u32 + 2) | 0x8000_0000
            };
            put(&mut disk, 9 * 0x400 + next * 4, &after.to_le_bytes()).unwrap();
            put(&mut disk, (FIRST + next) * 0x400, piece).unwrap();
            next += 2;
        }
        first
    };
    let count = files.len() + 2;
    // The root is the first piece, so its room is kept and written again at the end.
    write(&vec![0; count * 0x200]);
    let mut root = entry(FOLDER, count, 0, ".");
    root.extend(entry(FOLDER, 0, 0, ".."));
    for (path, data) in files {
        let (folder, name) = path.split_once('/').unwrap();
        let start = write(data);
        let mut inside = entry(FOLDER, 0, 0, ".");
        inside.extend(entry(FOLDER, 0, 0, ".."));
        inside.extend(entry(FILE, data.len(), start, name));
        let start = write(&inside);
        root.extend(entry(FOLDER, 3, start, folder));
    }
    for (index, piece) in root.chunks(0x400).enumerate() {
        put(&mut disk, (FIRST + index * 2) * 0x400, piece).unwrap();
    }
    if !with_checks {
        return disk;
    }
    let pages = disk.chunks(0x200).flat_map(|page| {
        // What a real card has is not needed to read it.
        page.iter().copied().chain([0xEE; 16])
    });
    pages.collect()
}
