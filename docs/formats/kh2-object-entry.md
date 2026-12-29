# KH2 object-entry table: independent bounded patcher

This module patches an existing KH2 `00objentry.bin` table in memory. It never
opens an installation and never writes a package directly. The PC adapter reads
the decoded base asset, applies every verified patch in profile order, rebuilds
the affected HED/PKG pair in staging, and commits it through the journaled
transaction layer.

## Evidence and layout

The public [OpenKH object-entry format documentation](https://openkh.dev/kh2/file/type/00objentry.html)
describes the semantic fields and enumerations. Independent read-only
observation of a user-owned PC installation established the surrounding table
shape used here:

- little-endian `u32` version, required to be `3`;
- little-endian `u32` record count;
- fixed 96-byte records;
- an opaque alignment tail up to the next 16-byte boundary.

The alignment bytes are not interpreted. Retail PC data can contain non-zero
values there, so the patcher preserves the complete tail byte-for-byte and
moves it to the new aligned end when records are appended.

Each record contains the documented object ID, type and subtype, draw priority,
weapon joint, fixed 32-byte model and animation names, flags, target type,
status and moveset IDs, weight, spawn limiter, page, shadow size, form, and four
additional spawn IDs.

## Declarative edits

The YAML root is a map keyed by object ID. Decimal and `0x` integer keys are
accepted by the YAML reader. An edit may declare:

- `ObjectId`, which must equal the map key;
- `ObjectType`, `ObjectSubtype`, `DrawPriority`, and `WeaponJoint`;
- `ModelName` and `AnimationName`, limited to 31 printable ASCII bytes;
- `Flags`, or each flag alone: `NoApdx`, `Before`, `FixColor`, `Fly`, `Scissoring`,
  `IsPirate`, `WallOcclusion`, and `Hift`;
- `ObjectTargetType`, `NeoStatus`, `NeoMoveset`, and `Weight`;
- `SpawnLimiter`, `Page`, `ObjectShadowSize`, and `ObjectForm`;
- `SpawnObject1` to `SpawnObject4`, and `Padding`.

The older names `SubType`, `Flag`, `TargetType`, `ShadowSize`, and `CommandMenuOption` are
also accepted. Types, sizes and forms can be a documented name or its number.

Missing fields preserve the original bytes. A new ID starts from a zeroed
record, must declare at least one field, and is appended in numeric order.
Existing records retain their input order.

## Validation and limits

The implementation rejects unknown YAML fields and enum values, duplicate
source or patch IDs, mismatched `ObjectId`, non-finite weights, malformed
headers, unexpected total lengths, invalid alignment, and overlong names.
Tables are limited to 8 MiB, patches to 1 MiB, and patches to 4,096 IDs.
Cancellation is checked throughout and returns no partial output.

Only the exact root target `00objentry.bin` is enabled. The table must belong
to the KH2 PC adapter. Unsupported root table kinds and nested object-entry
patches fail before any installed file is modified.
