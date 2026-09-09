# KH2 limit table

Status: bounded read/modify/write support.

The legacy `limt` list patch targets the exact type-2 `limt` entry in
`00battle.bin`. The implementation follows the published binary layout and
declarative field names. It does not use another manager's parser or runtime.

## Binary layout

The table begins with a `u32` file type equal to `2` and a `u32` record count.
It is followed by that many fixed 64-byte records with no trailing data:

| Offset | Type | Field |
| --- | --- | --- |
| 0 | `u8` | `Id` |
| 1 | `u8` | `Character` |
| 2 | `u8` | `Summon` |
| 3 | `u8` | `Group` |
| 4 | 32 bytes | null-terminated `FileName` |
| 36 | `u32` | `SpawnId` |
| 40 | `u16` | `Command` |
| 42 | `u16` | `Limit` |
| 44 | `u8` | `World` |
| 45 | 19 bytes | `Padding` |

## Declarative patch

Records are selected by the complete
`(Id, Character, Summon, Group, World)` key. This avoids ambiguous IDs and
prevents a partial patch from touching a different character, summon, group,
or world. Existing records accept partial edits and retain their order and
every omitted field exactly.

```yaml
- Id: 1
  Character: Sora
  Summon: None
  Group: 0
  World: 0
  Command: 49
```

Documented character and summon names are accepted. Numeric `u8` actor IDs
remain available for documented variants without a unique short name. A new
key must declare `FileName`, `SpawnId`, `Command`, and `Limit`; new records
append in ascending full-key order. Their padding defaults to zero. An explicit
non-empty `Padding` must contain exactly 19 bytes, while the commonly emitted
empty list leaves existing padding unchanged. `FileName` must contain 1 through
31 printable ASCII bytes so the stored 32-byte field is always terminated.

The native recipe is restricted to this exact route:

```toml
[[variants.operations.recipe.entries]]
selector = { by = "named", kind = 2, name = "limt" }
action = { kind = "list_patch", table = "kh2_limit", source = "content/limt.yml", size = 128, sha256 = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef" }
```

The parser rejects truncation, trailing data, wrong file types, duplicate
binary or patch keys, unknown actor names or fields, empty edits, incomplete
new records, invalid file names or padding, out-of-range values, excessive
input, and cancellation. It returns a new buffer only after the complete table
and patch pass validation.

## References

- [OpenKH 00battle file layout](https://openkh.dev/kh2/file/type/00battle.html)
- [OpenKH listpatch format information](https://openkh.dev/tool/GUI.ModsManager/listpatch_information.html)
- [OpenKH character dictionary](https://openkh.dev/kh2/dictionary/characters.html)
