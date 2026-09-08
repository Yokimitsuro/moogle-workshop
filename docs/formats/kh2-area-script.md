# KH2 area scripts

Status: experimental independent implementation.

Moogle Workshop compiles a bounded declarative source for a type-13 BAR entry.
The implementation was derived from public format examples and black-box output
comparison. It does not link to, execute, or distribute another manager.

An area-script binary is a sequence of four-byte-aligned program records. Each
record starts with a little-endian 16-bit program ID and 16-bit total record
size. The file ends with program ID `0xffff` and a zero size. Parsing rejects
truncation, duplicate IDs, invalid alignment, invalid sizes, trailing bytes,
and files larger than 8 MiB.

The verified declarative command subset is:

- `Program`, `Party DEFAULT`, `Party NO_FRIEND`, `Bgm`, `Layout`, and
  `MapScript`;
- `Capacity`, `Spawn`, `StatusFlag3`, `Mission`, `BattleLevel`, and `Unk1d`;
- `AreaSettings` containing `SetProgressFlag`, `SetEvent`, `SetPartyMenu`,
  `SetUnk05`, `SetInventory`, and `SetJump`;
- `SetJump` world identifiers `ZZ`, `ES`, `TT`, `DI`, `HB`, `BB`, `HE`, `AL`,
  `MU`, `PO`, `LK`, `LM`, `DC`, `WI`, `NM`, `WM`, `CA`, `TR`, and `EH`.

Numbers accept decimal or a `0x` hexadecimal prefix where unsigned values are
allowed. Quoted fixed-size fields accept bounded ASCII only. Unknown commands,
unknown worlds, invalid nesting, duplicate programs, oversized records, and
out-of-range values fail the complete profile before game files are staged.

Patch sources are applied in declared order. A declared program replaces the
same program ID while all undeclared original program bytes and their order are
preserved. A new program is appended at its first declaration; a later source
for the same ID wins. This lets multiple profile mods compose deterministically.

Each source is limited to 2 MiB and compilation checks cancellation between
lines, programs, sources, and binary records. The adapter reads and rebuilds the
containing BAR in staging, then uses the ordinary journaled HED/PKG transaction.
No declarative source is executed as code.
