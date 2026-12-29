# KH2 player parameter table

Moogle Workshop supports the `plrp` list stored at the exact route
`00battle.bin -> plrp (kind 2)`. A package cannot route this patch to another
asset or BAR entry.

## Binary layout

The table starts with little-endian version `1` and an unsigned record count.
Each fixed 128-byte record contains:

- `Id` (`u16`) and `Character` (`u8`), which form the record key;
- `Hp`, `Mp`, `Ap`, `Strength`, `Magic`, `Defense`, `ArmorSlotMax`,
  `AccessorySlotMax`, and `ItemSlotMax` (`u8`);
- exactly 32 little-endian `u16` item identifiers;
- 52 reserved bytes.

The reader rejects truncation, trailing data, and count overflow before
creating any output. Existing tables may contain repeated keys; patches select
the first matching record and preserve subsequent matches exactly.

## Patch YAML

The YAML is a sequence of keyed partial edits:

```yaml
- Id: 7
  Character: 1
  Ap: 200
  ItemSlotMax: 8
```

Existing records preserve omitted fields, item identifiers, reserved bytes,
and order. `Items` can have up to 32 values and the remaining places become zero.
`Padding` can be empty, which changes nothing, or have exactly 52 bytes.

A new `(Character, Id)` key may be appended only when every gameplay field and
`Items` are present. New records are appended in deterministic
key order and use zero reserved bytes unless `Padding` is explicitly supplied.

Parsing, validation, patching, staging, installation, and rollback remain
bounded and cancellation-aware. Invalid input fails before the installation is
modified.
