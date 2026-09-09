# KH2 party parameter table

Moogle Workshop supports the `prty` list stored at the exact nested route
`03system.bin -> pref (kind 1) -> prty (kind 2)`. A package cannot route this
patch to another asset or BAR entry.

## Binary layout

The table contains a little-endian count of exactly 70 pointer slots followed
by those 70 absolute little-endian pointers. A null pointer is an unavailable
slot. Non-null pointers may alias the same character record and must refer to a
canonical contiguous record region immediately after the pointer table.

Each 52-byte record contains these 13 little-endian `f32` values:

1. `WalkSpeed`
2. `RunSpeed`
3. `JumpHeight`
4. `TurnSpeed`
5. `HangHeight`
6. `HangMargin`
7. `StunTime`
8. `MpChargeTime`
9. `UpDownSpeed`
10. `DashSpeed`
11. `Acceleration`
12. `Brake`
13. `Subjective`

The reader rejects truncated or trailing data, non-canonical pointers,
overlapping records, and non-finite stored values.

## Patch YAML

The YAML maps documented character names to partial record edits:

```yaml
Sora:
  WalkSpeed: 5.5
  RunSpeed: 8.0
Donald:
  JumpHeight: 4.25
```

Supported names are `Sora`, `ValorForm`, `WisdomForm`, `MasterForm`,
`FinalForm`, `AntiForm`, `SoraLK`, `SoraLM`, `Donald`, `DonaldLK`, `DonaldLM`,
`Goofy`, `GoofyLK`, `Aladdin`, `Auron`, `Mulan`, `Ping`, `Tron`, `Mickey`,
`Beast`, `Jack`, `Simba`, `Sparrow`, `Riku`, `MagicCarpet`, `LightCycle`,
`SoraDie`, `Unknown1`, `Unknown2`, `GummiShip`, `RedRocket`, `Neverland`,
`Session`, and `LimitForm`.

Only declared fields change. Because character slots can share one record,
edits are applied in YAML order and a later alias can override an earlier field
of that shared record. A character whose slot is null in the installed table is
rejected rather than treating the file header as a record. Records and pointers
cannot be added or relocated.

Parsing, validation, patching, staging, installation, and rollback remain
bounded and cancellation-aware. Invalid input fails before the installation is
modified.
