# KH2 character level-up table

Status: bounded read/modify/write support.

The legacy `lvup` list patch targets the exact type-2 `lvup` entry in
`00battle.bin`. The implementation follows the published table layout and was
validated through read-only inspection of a user-owned PC installation. It
does not use another manager's parser or runtime.

## Binary layout

The complete supported table has this fixed structure:

- `u32` file type, exactly `2`;
- `u32` pointer count, exactly `14`;
- fourteen `u32` offsets measured in four-byte words;
- a required null first pointer followed by thirteen ordered character blocks;
- each character block starts with a `u32` count of exactly `99`;
- each block contains 99 fixed 16-byte records for levels 2 through 100.

The character pointers after the null sentinel are, in order: Sora/Roxas,
Donald, Goofy, Mickey, Auron, Ping/Mulan, Aladdin, Jack Sparrow, Beast, Jack
Skellington, Simba, Tron, and Riku.

Each level record contains:

| Offset | Type | Field |
| ---: | --- | --- |
| 0 | `i32` | Experience |
| 4 | `u8` | Strength |
| 5 | `u8` | Magic |
| 6 | `u8` | Defense |
| 7 | `u8` | AP |
| 8 | `u16` | Sword ability |
| 10 | `u16` | Shield ability |
| 12 | `u16` | Staff ability |
| 14 | `u16` | Padding |

## Declarative patch

The YAML is a mapping from character names to level mappings. Records are
partial; omitted fields retain their exact original bytes. Optional
`Character` and `Level` identity fields must agree with their enclosing keys.

```yaml
Sora:
  2:
    Character: Sora
    Level: 2
    Exp: 100
    Strength: 7
    SwordAbility: 577
Riku:
  100:
    Magic: 9
```

Common unambiguous legacy aliases such as `Roxas`, `PingMulan`,
`JackSparrow`, and `JackSkellington` are accepted. Alias collisions in the
same patch are rejected as duplicate character groups.

The native recipe is restricted to this exact route:

```toml
[[variants.operations.recipe.entries]]
selector = { by = "named", kind = 2, name = "lvup" }
action = { kind = "list_patch", table = "kh2_level_up", source = "content/lvup.yml", size = 128, sha256 = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef" }
```

The parser rejects truncation, trailing data, a non-null sentinel, reordered
or non-contiguous blocks, wrong record counts, duplicate edits, mismatched
identity fields, out-of-range levels, empty edits, excessive input, and
cancellation. It never resizes the table and returns a new buffer only after
the entire source and patch pass validation.

## References

- [OpenKH 00battle file layout](https://openkh.dev/kh2/file/type/00battle.html)
- [OpenKH listpatch format information](https://openkh.dev/tool/GUI.ModsManager/listpatch_information.html)
