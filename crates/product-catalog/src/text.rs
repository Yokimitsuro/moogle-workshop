//! Texts written by hand, sometimes with an old editor.

/// Old editors save one byte for each letter.
#[must_use]
pub fn decode_text(bytes: &[u8]) -> String {
    let bytes = bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(bytes);
    match std::str::from_utf8(bytes) {
        Ok(text) => text.to_owned(),
        Err(_) => bytes.iter().map(|&byte| char::from(byte)).collect(),
    }
}

/// The text without control characters, or nothing when it is empty.
#[must_use]
pub fn clean_text(text: &str, limit: usize) -> Option<String> {
    let text = text
        .chars()
        .filter(|letter| !letter.is_control() || *letter == '\n')
        .take(limit)
        .collect::<String>();
    let text = text.trim();
    (!text.is_empty()).then(|| text.to_owned())
}
