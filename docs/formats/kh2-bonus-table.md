# KH2 event bonus table

Status: bounded read/modify/write support.

The legacy `bons` list patch targets the exact type-2 `bons` entry in
`00battle.bin`. The implementation follows the published table layout and KH2
character dictionary. It does not use another manager's parser or runtime.

## Binary layout

The supported table contains:

- a `u32` file type, exactly `2`;
- a `u32` record count;
- that many fixed 16-byte records, with no trailing data.

Each record contains:

| Offset | Type | Field |
| ---: | --- | --- |
| 0 | `u8` | Reward ID |
| 1 | `u8` | Character ID |
| 2 | `u8` | HP increase |
| 3 | `u8` | MP increase |
| 4 | `u8` | Drive gauge upgrade |
| 5 | `u8` | Item slot upgrade |
| 6 | `u8` | Accessory slot upgrade |
| 7 | `u8` | Armor slot upgrade |
| 8 | `u16` | Bonus item 1 |
| 10 | `u16` | Bonus item 2 |
| 12 | `i32` | Unknown/padding field |

## Declarative patch

The YAML maps a reward ID to one or more named character records. Existing
records are partial; omitted fields retain their exact original bytes. Optional
`RewardId` and `CharacterId` identity fields must agree with their enclosing
keys. `Description` is accepted as bounded display-only metadata and does not
alter game bytes.

```yaml
2:
  Sora:
    RewardId: 2
    CharacterId: 1
    HpIncrease: 0
    BonusItem1: 99
    Description: Optional author note
```

The accepted names are the documented playable character IDs from Sora through
Ping. Unambiguous legacy spellings for Jack Sparrow and Jack Skellington, and
`Ping/Mulan`, are also accepted, and `Padding` is another name of the last field. A new `(RewardId, CharacterId)` identity must declare every
numeric payload field and is appended in deterministic numeric order.

The native recipe is restricted to this exact route:

```toml
[[variants.operations.recipe.entries]]
selector = { by = "named", kind = 2, name = "bons" }
action = { kind = "list_patch", table = "kh2_bonus", source = "content/bons.yml", size = 128, sha256 = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef" }
```

The parser rejects truncation, trailing data, wrong file types, duplicate
binary or patch identities, unknown fields, mismatched identities, incomplete
new records, empty edits, excessive input, and cancellation. It returns a new
buffer only after the complete table and patch pass validation.

## References

- [OpenKH 00battle file layout](https://openkh.dev/kh2/file/type/00battle.html)
- [OpenKH KH2 character IDs](https://openkh.dev/kh2/dictionary/characters.html)
- [OpenKH listpatch format information](https://openkh.dev/tool/GUI.ModsManager/listpatch_information.html)
