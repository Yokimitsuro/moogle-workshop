# PE header inspection

Moogle Workshop reads a minimal, bounded subset of the Microsoft Portable
Executable header to establish executable architecture during installation
detection. It does not parse resources, code sections, imports, or game data.

The field layout and constants come from Microsoft's
[PE format specification](https://learn.microsoft.com/en-us/windows/win32/debug/pe-format).

## Read fields

1. Require the two-byte `MZ` DOS signature.
2. Read the little-endian PE header offset at DOS offset `0x3c`.
3. Bound that offset to 1 MiB by default and to the actual file length.
4. Require the four-byte `PE\0\0` signature.
5. Read the 20-byte COFF header: machine, section count, timestamp, optional
   header size, and characteristics.
6. Require 1 through 96 sections, matching the Windows loader limit.
7. Bound the complete optional header to the actual file length.
8. Accept only optional-header magic `0x10b` (PE32) or `0x20b` (PE32+).

Initial machine identities are `0x014c` (x86), `0x8664` (AMD64), and `0xaa64`
(ARM64). Unknown machine values remain observable but cannot satisfy a
game-adapter architecture requirement.

The COFF timestamp is evidence only and is never trusted as wall-clock time.
An executable program must set `IMAGE_FILE_EXECUTABLE_IMAGE` and must not set
`IMAGE_FILE_DLL`.

Synthetic fixtures cover valid AMD64/PE32+, truncation, invalid signatures,
excessive PE offsets, excessive section counts, and unsupported magic values.
No copyrighted executable bytes are committed.
