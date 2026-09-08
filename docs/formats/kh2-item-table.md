# KH2 item table

Status: independently specified experimental subset.

KH2 stores the item and item-stat tables consecutively in the `item` list
entry of `03system.bin`. Moogle Workshop selects only the exact BAR entry
`(kind: 2, name: item)` and rejects every other container or selector.

## Binary layout

Both tables use little-endian integers. The item table starts with version `6`
and a `u32` count followed by exactly that many 24-byte records. The item-stat
table immediately follows it, with version `0`, a `u32` count, and 16-byte
records. Counts must consume the complete entry; trailing bytes, duplicate IDs,
unknown base item categories, impossible lengths, and unsupported versions are
rejected.

The item fields are `Id`, `Type`, `Flag0`, `Flag1`, `Rank`, `StatEntry`, `Name`,
`Description`, `ShopBuy`, `ShopSell`, `Command`, `Slot`, `Picture`, `Icon1`, and
`Icon2`. `Type` accepts documented category names or an integer from 0 through
23. `Rank` is accepted only as a verified numeric byte; unverified symbolic
rank names fail closed.

The statistic fields are `Id`, `Ability`, `Attack`, `Magic`, `Defense`,
`AbilityPoints`, `Unknown08`, `FireResistance`, `IceResistance`,
`LightningResistance`, `DarkResistance`, `Unknown0d`, `GeneralResistance`, and
`Unknown`.

## Declarative patch

```yaml
Items:
- Id: 1
  Name: 100
- Id: 768
  Type: Keyblade
  StatEntry: 80
  InsertAfter: 1
Stats:
- Id: 7
  Attack: 9
```

Existing records retain their position and every undeclared byte. New items
require `Type` and may declare one existing `InsertBefore` or `InsertAfter`
anchor; otherwise they append in source order. Existing items cannot request a
new position. New statistic records append in source order. Duplicate edits,
missing anchors, empty edits, unknown fields, and out-of-range integers are
rejected.

Patch input is limited to 1 MiB, the combined result to 8 MiB, and one document
to 4,096 item plus statistic edits. Multiple profile patches compose from low
to high priority. Validation, reconstruction, and cancellation complete in
staging before the original package is replaced. Any failure rejects the whole
profile and leaves the installation unchanged.

## Portable package representation

```toml
[[variants.operations]]
kind = "transform"
target = { path = "03system.bin" }

[variants.operations.recipe]
format = "bar_v1"

[[variants.operations.recipe.entries]]
selector = { by = "named", kind = 2, name = "item" }
action = { kind = "list_patch", table = "kh2_item", source = "content/items.yml", size = 96, sha256 = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef" }
```

Root item actions, other targets, and other BAR selectors are unsupported.
