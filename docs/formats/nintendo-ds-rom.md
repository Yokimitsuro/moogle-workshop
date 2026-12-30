# Nintendo DS ROM structural check

## Purpose

The external-tool adapter performs a minimal, bounded structural check before
passing a user-owned Nintendo DS ROM to a separately verified emulator. This
check is not a content identity test and does not prove that a ROM is a
particular game or an authentic dump.

## Bounded fields

The parser reads exactly the first `0x200` bytes and validates these
little-endian header fields:

| Offset | Size | Meaning | Constraint |
| --- | ---: | --- | --- |
| `0x000` | 12 | title | not entirely zero |
| `0x00C` | 4 | game code | ASCII alphanumeric |
| `0x020` | 4 | ARM9 ROM offset | at least `0x200` |
| `0x02C` | 4 | ARM9 size | nonzero; checked end is within the file |
| `0x030` | 4 | ARM7 ROM offset | at least `0x200` |
| `0x03C` | 4 | ARM7 size | nonzero; checked end is within the file |

Offsets and sizes are widened to 64 bits and added with checked arithmetic.
The whole file must be a regular, non-symbolic-link file no larger than 1 GiB.
Only the fixed filenames documented by the integrated release are considered:
`days.nds` and `recoded.nds`.

## Failure behavior

Truncated headers, empty identity fields, invalid executable ranges, symbolic
links and oversized files are rejected before process launch. This check does not read the
rest of the ROM.

The ROM of the player is never changed. When a profile has mods, `adapter-ds` writes a copy
with the changed files in the folder of the application, as explained in
[KHMelonMix](../khmelonmix-integration.md).

Synthetic fixtures cover a valid header, truncation and an out-of-range ARM
payload. No copyrighted game data is stored in the repository or tests.
