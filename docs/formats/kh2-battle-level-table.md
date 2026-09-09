# KH2 battle-level table

Status: bounded read/modify/write support.

The legacy `btlv` list patch targets the exact type-2 `btlv` entry in
`00battle.bin`. The implementation follows the published binary layout and
declarative field names. It does not use another manager's parser or runtime.

## Binary layout

The table contains a `u32` file type equal to `1`, a `u32` record count, and
that many fixed 32-byte records with no trailing data. Each record stores an
`i32` ID, an `i32` progress flag, nineteen `u8` world levels, and five padding
bytes.

## Declarative patch

Existing records accept partial edits. Omitted world levels, the progress flag,
and padding keep their exact original values. An empty `Padding: []` declaration
is accepted as inert legacy metadata.

```yaml
- Id: 0
  ProgressFlag: 0x1099
  TwilightTown: 3
  HollowBastion: 4
  Padding: []
```

A new ID must declare the progress flag and all nineteen world levels. New
records append in ascending ID order. Their padding defaults to five zero bytes;
an explicit non-empty padding value must contain exactly five bytes.

The native recipe is restricted to this exact route:

```toml
[[variants.operations.recipe.entries]]
selector = { by = "named", kind = 2, name = "btlv" }
action = { kind = "list_patch", table = "kh2_battle_level", source = "content/btlv.yml", size = 128, sha256 = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef" }
```

The parser rejects truncation, trailing data, wrong file types, duplicate
binary or patch IDs, unknown fields, empty edits, incomplete new records,
invalid padding, out-of-range values, excessive input, and cancellation. It
returns a new buffer only after the complete table and patch pass validation.

## References

- [OpenKH 00battle file layout](https://openkh.dev/kh2/file/type/00battle.html)
- [OpenKH listpatch format information](https://openkh.dev/tool/GUI.ModsManager/listpatch_information.html)
