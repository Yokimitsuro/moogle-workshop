//! Numbers and names inside the bytes of a save. The numbers are little-endian.

pub(crate) fn part(data: &[u8], at: usize, length: usize) -> Option<&[u8]> {
    data.get(at..at.checked_add(length)?)
}

pub(crate) fn number(data: &[u8], at: usize, length: usize) -> Option<u32> {
    let bytes = part(data, at, length)?;
    let number = bytes.iter().rev();
    Some(number.fold(0, |number, byte| number << 8 | u32::from(*byte)))
}

/// All the numbers of four bytes, one after the other.
pub(crate) fn numbers(data: &[u8]) -> impl Iterator<Item = u32> {
    let (numbers, _) = data.as_chunks::<4>();
    numbers.iter().map(|bytes| u32::from_le_bytes(*bytes))
}

pub(crate) fn u16_at(data: &[u8], at: usize) -> Option<u16> {
    number(data, at, 2).and_then(|number| u16::try_from(number).ok())
}

pub(crate) fn u32_at(data: &[u8], at: usize) -> Option<u32> {
    number(data, at, 4)
}

/// The same, for a position or a length.
pub(crate) fn size_at(data: &[u8], at: usize) -> Option<usize> {
    u32_at(data, at).and_then(|number| usize::try_from(number).ok())
}

pub(crate) fn i64_at(data: &[u8], at: usize) -> Option<i64> {
    let bytes = part(data, at, 8)?.try_into().ok()?;
    Some(i64::from_le_bytes(bytes))
}

/// Writes only when everything fits.
pub(crate) fn put(data: &mut [u8], at: usize, value: &[u8]) -> Option<()> {
    let end = at.checked_add(value.len())?;
    data.get_mut(at..end)?.copy_from_slice(value);
    Some(())
}

pub(crate) fn put_number(data: &mut [u8], at: usize, length: usize, value: u32) -> Option<()> {
    put(data, at, value.to_le_bytes().get(..length)?)
}

/// A name that ends at the first zero. None when it is empty or has something strange.
pub(crate) fn name(bytes: &[u8]) -> Option<&str> {
    let text = bytes.split(|byte| *byte == 0).next()?;
    let text = std::str::from_utf8(text).ok()?;
    (!text.is_empty() && text.chars().all(|it| it.is_ascii_graphic() || it == ' ')).then_some(text)
}

/// The CRC-32 of a PNG, over several pieces.
pub(crate) fn crc32(pieces: &[&[u8]]) -> u32 {
    const TABLE: [u32; 256] = reflected();
    let bytes = pieces.iter().copied().flatten();
    !bytes.fold(u32::MAX, |crc, byte| {
        crc >> 8 ^ TABLE[usize::from(crc.to_le_bytes()[0] ^ byte)]
    })
}

const fn reflected() -> [u32; 256] {
    let mut table = [0; 256];
    let mut index = 0;
    while index < 256 {
        #[expect(clippy::cast_possible_truncation, reason = "it is below 256")]
        let mut crc = index as u32;
        let mut bit = 0;
        while bit < 8 {
            crc = crc >> 1 ^ if crc & 1 == 1 { 0xEDB8_8320 } else { 0 };
            bit += 1;
        }
        table[index] = crc;
        index += 1;
    }
    table
}
