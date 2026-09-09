# KH2 voice table

Status: bounded read/modify/write support.

The legacy `vtbl` list patch targets the exact type-2 `vtbl` entry in
`00battle.bin`. The implementation follows the published binary layout and
declarative field names. It does not use another manager's parser or runtime.

## Binary layout

The table begins with a `u32` file type equal to `1` and a `u32` record count.
It is followed by that many fixed 14-byte records with no trailing data:

| Offset | Type | Field |
| --- | --- | --- |
| 0 | `u8` | `CharacterId` |
| 1 | `u8` | `Id` |
| 2 | `u8` | `Priority` |
| 3 | `u8` | `Reserved` |
| 4 | `i8` | voice 1 `VsbIndex` |
| 5 | `i8` | voice 1 `Weight` |
| 6 | `i8` | voice 2 `VsbIndex` |
| 7 | `i8` | voice 2 `Weight` |
| 8 | `i8` | voice 3 `VsbIndex` |
| 9 | `i8` | voice 3 `Weight` |
| 10 | `i8` | voice 4 `VsbIndex` |
| 11 | `i8` | voice 4 `Weight` |
| 12 | `i8` | voice 5 `VsbIndex` |
| 13 | `i8` | voice 5 `Weight` |

## Declarative patch

Records are selected by the complete `(CharacterId, Id)` key. A bounded,
read-only observation of a user-owned PC table found repeated values in both
individual columns but no duplicate pairs, confirming that neither field is a
safe identity by itself. No game bytes, paths, or record contents are committed.

Existing records accept partial edits and retain their order and every omitted
field exactly:

```yaml
- Id: 26
  CharacterId: 1
  Priority: 1
  Voices:
    - { VsbIndex: 5, Weight: 100 }
    - { VsbIndex: -1, Weight: 0 }
    - { VsbIndex: -1, Weight: 0 }
    - { VsbIndex: -1, Weight: 0 }
    - { VsbIndex: 6, Weight: 5 }
```

A declared `Voices` field must contain exactly five pairs because the binary
record has no count or variable-length region. A new key must declare
`Priority`, all five `Voices`, and `Reserved`; complete new records append in
ascending key order.

The native recipe is restricted to this exact route:

```toml
[[variants.operations.recipe.entries]]
selector = { by = "named", kind = 2, name = "vtbl" }
action = { kind = "list_patch", table = "kh2_voice", source = "content/vtbl.yml", size = 128, sha256 = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef" }
```

The parser rejects truncation, trailing data, wrong file types, duplicate
binary or patch keys, unknown fields, empty edits, incomplete new records,
voice arrays of any other length, out-of-range values, excessive input, and
cancellation. It returns a new buffer only after the complete table and patch
pass validation.

## References

- [OpenKH 00battle file layout](https://openkh.dev/kh2/file/type/00battle.html)
- [OpenKH listpatch format information](https://openkh.dev/tool/GUI.ModsManager/listpatch_information.html)
