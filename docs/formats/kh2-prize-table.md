# KH2 prize table

Status: bounded read/modify/write support.

The legacy `przt` list patch targets the exact type-2 `przt` entry in
`00battle.bin`. The implementation follows the published binary layout and
declarative field names. It does not use another manager's parser or runtime.

## Binary layout

The table contains a `u32` file type equal to `2`, a `u32` record count, and
that many fixed 24-byte records with no trailing data. A record contains its
`u16` ID; nine `u8` HP, money, MP, and drive-orb counts; one preserved padding
byte; and three `(u16 item, i16 percentage)` pairs.

## Declarative patch

Existing records accept partial edits. Omitted fields and the padding byte keep
their exact original values.

```yaml
- Id: 1
  BigHpOrbs: 1
  BigMoneyOrbs: 2
  Item1: 99
  Item1Percentage: 25
```

A new ID must declare all nine orb counts and all three item/percentage pairs.
New records are appended in ascending ID order. Negative percentages are
preserved as signed 16-bit values because that is the documented storage type.

The native recipe is restricted to this exact route:

```toml
[[variants.operations.recipe.entries]]
selector = { by = "named", kind = 2, name = "przt" }
action = { kind = "list_patch", table = "kh2_prize", source = "content/przt.yml", size = 128, sha256 = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef" }
```

The parser rejects truncation, trailing data, wrong file types, duplicate
binary or patch IDs, unknown fields, empty edits, incomplete new records,
out-of-range numeric values, excessive input, and cancellation. It returns a
new buffer only after the complete table and patch pass validation.

## References

- [OpenKH 00battle file layout](https://openkh.dev/kh2/file/type/00battle.html)
- [OpenKH listpatch format information](https://openkh.dev/tool/GUI.ModsManager/listpatch_information.html)
