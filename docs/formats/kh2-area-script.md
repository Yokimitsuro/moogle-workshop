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

All publicly documented top-level opcodes are supported. The verified
declarative commands are:

- `Spawn`, `MapVisibility`, `RandomSpawn`, `CasualSpawn`, `Capacity`,
  `AllocEnemy`, `EnemyHistoryDepth`, `GimmickHistoryDepth`, `SpawnAlt`,
  `MapScript`, `BarrierFlag`, `NaviMap`, `Party`, `Bgm`, `MsgWall`,
  `AllocPacket`, and `Camera`;
- `StatusFlag3`, `Mission`, `Bar`, `StatusFlag5`, `AllocEffect`, `Progress`,
  `VisibilityOn`, `VisibilityOff`, `Recov`, `BattleLevel`, and `Gacha`;
- `If Entrance` blocks containing ordinary commands;
- `AreaSettings` containing `SetEvent`, `SetJump`, `SetProgressFlag`,
  `SetMenuFlag`, `SetMember`, `SetUnk05`, multi-item `SetInventory`,
  `SetPartyMenu`, and `SetUnkFlag`;
- every documented `Party` layout: `NO_FRIEND`, `DEFAULT`, `W_FRIEND`,
  `W_FRIEND_IN`, `W_FRIEND_FIX`, `W_FRIEND_ONLY`, and `DONALD_ONLY`;
- `SetJump` world identifiers `ZZ`, `ES`, `TT`, `DI`, `HB`, `BB`, `HE`, `AL`,
  `MU`, `PO`, `LK`, `LM`, `DC`, `WI`, `NM`, `WM`, `CA`, `TR`, and `EH`.

The legacy aliases `Unk06`, `Unk07`, `Unk0e`, `Layout`, `Unk1d`, and
`Unk1f` remain accepted so existing packages continue to compile unchanged.

`SetJump` reads its documented options as named pairs. They may appear in any
order, and omitted options retain the format's zero default. Duplicate options,
unknown option names, and incomplete pairs fail closed instead of producing an
ambiguous jump.

Signed numbers accept decimal or their exact 32-bit `0x` hexadecimal bit
pattern. Quoted fixed-size fields accept bounded ASCII only. A `#` starts an
inline comment outside a quoted string. Nested `If` or `AreaSettings` blocks,
unknown commands, unknown worlds, invalid or unaligned nesting, duplicate
programs, oversized records, and out-of-range values fail the complete profile
before game files are staged.

Patch sources are applied in declared order. A declared program replaces the
same program ID while all undeclared original program bytes and their order are
preserved. A new program is appended at its first declaration, also in an entry that the
original file does not have; a later source
for the same ID wins. This lets multiple profile mods compose deterministically.

Each source is limited to 2 MiB and compilation checks cancellation between
lines, programs, sources, and binary records. The adapter reads and rebuilds the
containing BAR in staging, then uses the ordinary journaled HED/PKG transaction.
No declarative source is executed as code.
