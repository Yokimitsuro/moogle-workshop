# KH2 selection table

Status: independently implemented from public format documentation and
synthetic fixtures.

The `slct` list patch targets the root `14mission.bin` asset. It controls
pause-menu choices and related sequences. Moogle Workshop does not use another
manager's runtime or parser.

## Binary layout

All integers are little-endian.

| Offset | Type | Meaning |
| --- | --- | --- |
| 0x00 | `u32` | file type, exactly `2` |
| 0x04 | `u32` | record count |
| 0x08 | record array | exactly `count * 64` bytes |

Each 64-byte record contains:

| Offset | Type | Meaning |
| --- | --- | --- |
| 0x00 | `u16` | selection ID |
| 0x02 | `u8` | choice count |
| 0x03 | `u8` | default choice index |
| 0x04 | 4 × 4 bytes | up to four `u16` function and `u16` message-ID pairs |
| 0x14 | `i16` | base sequence |
| 0x16 | `i16` | title sequence |
| 0x18 | `i32` | information |
| 0x1c | `u32` | entry ID |
| 0x20 | `i32` | task |
| 0x24 | `u8` | pause mode |
| 0x25 | `u8` | flag |
| 0x26 | `u8` | sound pause |
| 0x27 | 25 bytes | explicit padding |

The public format specification is
[Kingdom Hearts II - 14mission.bin](https://openkh.dev/kh2/file/type/14mission.html).
The public declarative field names are documented in the
[`slct` listpatch example](https://openkh.dev/tool/GUI.ModsManager/listpatch_information.html#slct-source-example).

## YAML contract

The patch is a non-empty sequence of complete records using the public
`Id`, `ChoiceNum`, `ChoiceDefault`, `Choice`, `BaseSequence`,
`TitleSequence`, `Information`, `EntryId`, `Task`, `PauseMode`,
`Flag`, `SoundPause`, and `Padding` fields. Unknown or missing fields,
duplicate IDs, more than four choices, mismatched choice counts, out-of-range
defaults, and padding other than exactly 25 bytes are rejected.

Matching IDs are replaced without moving them. New IDs append in YAML order.
Multiple profile patches compose from low to high priority.

## Safety properties

- The original buffer is borrowed and never mutated.
- Table bytes, patch bytes, record count, arithmetic and output size are bounded.
- The type, count, exact length and unique original IDs are validated before
  output allocation.
- Cancellation is checked before parsing, while scanning and encoding, during
  application and before returning.
- Adapter validation allows this kind only for KH2 `14mission.bin`.
- Staged output is committed through the journaled HED/PKG transaction; failures
  and cancellation leave the installation unchanged, and rollback restores the
  exact original bytes.
