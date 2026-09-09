# KH2 enemy level parameters

Status: independently specified experimental subset.

The legacy `lvpm` list patch targets the exact type-2 `lvpm` entry in
`00battle.bin`. It contains the multipliers and limits applied to enemy base
statistics for each level.

## Validated binary layout

The table has no header. It consists of exactly 99 consecutive 12-byte records,
identified by their zero-based position from level `0` through level `98`.
Every record contains six little-endian unsigned 16-bit values:

| Offset | YAML field |
| --- | --- |
| `0x00` | `HpMultiplier` |
| `0x02` | `Strength` |
| `0x04` | `Defense` |
| `0x06` | `MaxStrength` |
| `0x08` | `MinStrength` |
| `0x0a` | `Experience` |

Any other input length is ambiguous and rejects the complete patch.

## Declarative patch

The YAML is a sequence of records with a required `Level` and at least one of
the six fields above. Undeclared fields retain their original bytes. Duplicate
levels, levels outside `0..98`, empty edits, unknown keys, and values outside
the unsigned 16-bit range fail before output is returned. The fixed table
cannot be extended.

Patch input is limited to 1 MiB and 4,096 parsed edits, although the unique
level rule limits an accepted document to 99 edits. Cancellation is checked
while validating and applying records. Multiple patches compose from low to
high profile priority in transaction-owned staging; failure or cancellation
leaves the installation unchanged.

## Portable package representation

```toml
[[variants.operations]]
kind = "transform"
target = { path = "00battle.bin" }

[variants.operations.recipe]
format = "bar_v1"

[[variants.operations.recipe.entries]]
selector = { by = "named", kind = 2, name = "lvpm" }
action = { kind = "list_patch", table = "kh2_level_params", source = "content/lvpm.yml", size = 96, sha256 = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef" }
```

Root level-parameter actions, other targets, and other BAR selectors are
rejected before staging.

## Public specifications

- [OpenKH list-patch information](https://openkh.dev/tool/GUI.ModsManager/listpatch_information.html)
- [OpenKH 00battle file layout](https://openkh.dev/kh2/file/type/00battle.html)
