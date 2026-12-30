use thiserror::Error;

/// Structural PE header failure.
#[derive(Debug, Error)]
pub enum PeError {
    /// Reader or seek failure.
    #[error(transparent)]
    Io(#[from] std::io::Error),
    /// File is too short for the requested header field.
    #[error("PE file is truncated")]
    Truncated,
    /// DOS signature is not `MZ`.
    #[error("missing MZ signature")]
    InvalidDosSignature,
    /// PE header offset exceeds the configured bound.
    #[error("PE header offset {actual} exceeds maximum {maximum}")]
    PeOffsetTooLarge { actual: u64, maximum: u64 },
    /// Signature is not `PE\\0\\0`.
    #[error("missing PE signature")]
    InvalidPeSignature,
    /// Section count is outside the Windows loader range.
    #[error("PE section count {0} is outside 1..=96")]
    InvalidSectionCount(u16),
    /// Optional header is missing its magic field or extends beyond the file.
    #[error("invalid PE optional header size {0}")]
    InvalidOptionalHeaderSize(u16),
    /// Optional header magic is not PE32 or PE32+.
    #[error("unsupported PE optional header magic 0x{0:04x}")]
    UnsupportedOptionalMagic(u16),
}
