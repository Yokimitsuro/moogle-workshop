# KH2 treasure list: independent bounded patcher

Status: experimental recipe subset.

This module patches an existing KH2 treasure table in memory. It can add records, but it
does not create tables, remove records, execute scripts, or write directly to a game
installation. The adapter reads the exact `trsr` entry from a validated BAR,
applies verified YAML patches in profile precedence order, rebuilds the BAR in
staging, and commits the enclosing HED/PKG pair through the journaled transaction
engine.

All integers are little-endian. The table starts with:

| Offset | Width | Meaning |
|---|---:|---|
| 0 | 2 | File type; must be `3` |
| 2 | 2 | Record count |

Each record is exactly 12 bytes:

| Record offset | Width | Patch field |
|---|---:|---|
| 0 | 2 | Record ID; lookup key, never changed |
| 2 | 2 | `ItemId` |
| 4 | 1 | `Type` (`Chest`, `Event`, or a byte) |
| 5 | 1 | `World` (`WorldId` is also accepted) |
| 6 | 1 | `Room` (`RoomIndex` is also accepted) |
| 7 | 1 | `RoomChestIndex` |
| 8 | 2 | `EventId` |
| 10 | 2 | `OverallChestIndex` |

The YAML document maps an existing numeric record ID to one or more fields:

```yaml
2:
  ItemId: 347
  EventId: 4660
```

`Id` may repeat the numeric map key and must match it. `EventId` and
`OverallChestIndex` accept signed 16-bit values. The numeric map key remains
the immutable treasure record identity, while `ItemId` selects the awarded
item.

Unknown fields, duplicate YAML keys, duplicate IDs in the original table,
implicit new IDs, empty edits, trailing binary bytes and out-of-range values
are rejected. A missing map key creates a zero-default record only when `Id`
is present and matches it exactly. New records are appended in numeric order;
existing record order, IDs, and undeclared fields stay unchanged. When several
mods patch the same record, profile order is applied from low to high
precedence and the later declaration wins only for fields it names.

The binary table is limited to 8 MiB and each YAML patch to 1 MiB. Aggregate
patch data for one archive action is limited to 64 MiB. Reads and patch
application check cancellation; failure leaves the input untouched and the
adapter removes incomplete staging output. Installation and rollback use the
same durable transaction boundary as the containing package pair.

Synthetic fixtures cover exact field edits, multi-mod composition, truncation,
header and size validation, duplicate and missing IDs, invalid YAML,
cancellation at every adapter observation boundary, installation, and exact
byte rollback. No retail-game or third-party mod payload is part of these tests.

The field evidence and consultation dates are retained in the repository's
internal clean-room research log.
