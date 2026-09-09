# KH2 magic table

Status: bounded read/modify/write support.

The legacy `magc` list patch targets the exact type-2 `magc` entry in
`00battle.bin`. The implementation follows the published binary layout and
declarative field names. It does not use another manager's parser or runtime.

## Binary layout

The table begins with a `u32` file type equal to `1` and a `u32` record count.
It is followed by that many fixed 56-byte records with no trailing data:

| Offset | Type | Field |
| --- | --- | --- |
| 0 | `u8` | `Id` |
| 1 | `u8` | `Level` |
| 2 | `u8` | `World` |
| 3 | byte | padding |
| 4 | 32 bytes | null-terminated `FileName` |
| 36 | `u16` | `Item` |
| 38 | `u16` | `Command` |
| 40 | `i16` | `GroundMotion` |
| 42 | `i16` | `GroundBlend` |
| 44 | `i16` | `FinishMotion` |
| 46 | `i16` | `FinishBlend` |
| 48 | `i16` | `AirMotion` |
| 50 | `i16` | `AirBlend` |
| 52 | byte | `Voice` |
| 53 | byte | `VoiceFinisher` |
| 54 | byte | `VoiceSelf` |
| 55 | byte | padding |

## Declarative patch

Records are selected by the complete `(Id, Level, World)` key. Existing
records accept partial edits and retain their order, padding, and every omitted
field exactly. Voice fields accept `-1` as the published sentinel for byte
value `255`.

```yaml
- Id: 0
  Level: 1
  World: 0
  Command: 49
  VoiceSelf: -1
```

A new key must declare every data field. New records append in ascending
`(Id, Level, World)` order with zero padding. `FileName` must contain 1 through
31 printable ASCII bytes so the stored 32-byte field is always terminated.

The native recipe is restricted to this exact route:

```toml
[[variants.operations.recipe.entries]]
selector = { by = "named", kind = 2, name = "magc" }
action = { kind = "list_patch", table = "kh2_magic", source = "content/magc.yml", size = 128, sha256 = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef" }
```

The parser rejects truncation, trailing data, wrong file types, duplicate
binary or patch keys, unknown fields, empty edits, incomplete new records,
invalid file names, out-of-range values, excessive input, and cancellation. It
returns a new buffer only after the complete table and patch pass validation.

## References

- [OpenKH 00battle file layout](https://openkh.dev/kh2/file/type/00battle.html)
- [OpenKH listpatch format information](https://openkh.dev/tool/GUI.ModsManager/listpatch_information.html)
