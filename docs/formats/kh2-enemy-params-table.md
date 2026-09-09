# KH2 enemy-parameter table

Status: independently implemented bounded `enmp` list patch.

## Sources and scope

The field layout and legacy YAML names follow the public
[KH2 `00battle.bin` format documentation](https://openkh.dev/kh2/file/type/00battle.html#enmp)
and the public
[`enmp` listpatch example](https://openkh.dev/tool/GUI.ModsManager/listpatch_information.html#enmp-source-example).
The implementation does not use another manager or its runtime.

This table is accepted only as the exact type-2 `enmp` BAR entry of
`00battle.bin` for the KH2 game adapter. Other routes fail before staging.

## Binary layout

The little-endian header is eight bytes:

| Offset | Type | Meaning |
| ---: | --- | --- |
| 0 | `u32` | file type, exactly `2` |
| 4 | `u32` | record count |

Each record is exactly 92 bytes:

| Offset | Type | YAML field |
| ---: | --- | --- |
| 0 | `u16` | `Id` |
| 2 | `u16` | `Level` |
| 4 | `u16[32]` | `Health` |
| 68 | `u16` | `MaxDamage` |
| 70 | `u16` | `MinDamage` |
| 72 | `u16` | `PhysicalWeakness` |
| 74 | `u16` | `FireWeakness` |
| 76 | `u16` | `IceWeakness` |
| 78 | `u16` | `ThunderWeakness` |
| 80 | `u16` | `DarkWeakness` |
| 82 | `u16` | `LightWeakness` |
| 84 | `u16` | `GeneralWeakness` |
| 86 | `u16` | `Experience` |
| 88 | `u16` | `Prize` |
| 90 | `u16` | `BonusLevel` |

The table length must equal `8 + count * 92`; trailing bytes, duplicate IDs,
overflow, and truncation are rejected. `Level` accepts `0..=99`: zero selects
the world's battle level, while 1 through 99 select an explicit level.

## Declarative patch behavior

The YAML root is a non-empty sequence of records identified by `Id`. Existing
records retain their original order and every omitted field. A `Health` list
contains one through 32 values and replaces only those leading slots, preserving
the remaining original slots. This also accepts concise legacy patches without
inventing missing health values.

A new ID must declare every documented field and exactly 32 health values. New
records append in ascending ID order. Duplicate patch IDs and unknown YAML fields
fail closed. Multiple profile patches compose from low to high priority, so a
later patch replaces only the fields it declares.

## Safety and transaction boundary

- Base tables and YAML sources use the shared 8 MiB and 1 MiB limits.
- At most 4,096 patch records are accepted.
- Cancellation is observed while validating records and applying patches.
- The patcher returns a new byte vector and never opens installation files.
- The adapter rebuilds the surrounding BAR and HED/PKG pair in transaction-owned
  staging, validates it, and installs it through the journaled transaction layer.
- Invalid input, an unsupported route, or cancellation leaves the installation
  and staging directory unchanged.
