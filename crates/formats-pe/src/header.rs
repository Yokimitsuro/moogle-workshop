//! The fields of the header that we use.

const IMAGE_FILE_EXECUTABLE_IMAGE: u16 = 0x0002;
const IMAGE_FILE_DLL: u16 = 0x2000;

/// Target machine declared by the COFF header.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Machine {
    /// Intel 386 or compatible.
    I386,
    /// AMD64/x86-64.
    Amd64,
    /// ARM64.
    Arm64,
    /// A machine value not needed by the initial manager.
    Other(u16),
}

/// Optional-header address model.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PeKind {
    /// PE32 (`0x10b`).
    Pe32,
    /// PE32+ (`0x20b`).
    Pe32Plus,
}

/// Validated fields needed for installation evidence.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PeHeader {
    /// File offset of the PE signature.
    pub pe_offset: u32,
    /// COFF target machine.
    pub machine: Machine,
    /// Number of section table entries.
    pub number_of_sections: u16,
    /// COFF timestamp retained as evidence, without treating it as trustworthy time.
    pub timestamp: u32,
    /// Declared optional-header size.
    pub optional_header_size: u16,
    /// PE32 or PE32+ magic.
    pub kind: PeKind,
    /// COFF characteristic flags.
    pub characteristics: u16,
}

impl PeHeader {
    /// Whether COFF marks this file as an executable image rather than a DLL.
    #[must_use]
    pub const fn is_program(&self) -> bool {
        self.characteristics & IMAGE_FILE_EXECUTABLE_IMAGE != 0
            && self.characteristics & IMAGE_FILE_DLL == 0
    }

    /// Whether COFF marks this file as a loadable DLL image.
    #[must_use]
    pub const fn is_dll(&self) -> bool {
        self.characteristics & IMAGE_FILE_EXECUTABLE_IMAGE != 0
            && self.characteristics & IMAGE_FILE_DLL != 0
    }
}
