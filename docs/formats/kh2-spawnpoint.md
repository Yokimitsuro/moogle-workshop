# KH2 spawnpoints

Status: independently specified, bounded experimental writer.

The legacy `spawnpoint` recipe targets a type-12 entry in a KH2 area BAR. Its
YAML source is compiled during staging; the source is never executed and the
installed archive is untouched until the complete output has been validated.

## Binary layout

All integers and IEEE-754 single-precision values are little-endian. The file
begins with `u32 version = 2` and a `u32` group count. Each group is encoded
immediately after the preceding group's variable records.

The 44-byte group header contains:

| Offset | Field |
| ---: | --- |
| 0 | `u8 Type` |
| 1 | `u8 Flag` |
| 2 | `u16 Id` |
| 4 | `u16` entity count |
| 6 | `u16` event-activator count |
| 8 | `u16` walk-path count |
| 10 | `u16` return-parameter count |
| 12 | `u16` signal count |
| 14 | zero padding |
| 16 | four `u8` teleport fields: Place, Door, World, Unknown |
| 20 | `u32 Unk20` |
| 24 | `u32 Unk24` |
| 28 | 16 reserved zero bytes |

Records follow in this order:

- entities: 64 bytes each, containing the declared object ID, six position and
  rotation floats, spawn flags and arguments, followed by 18 reserved zeros;
- event activators: 64 bytes each, containing shape and option, nine position,
  scale and rotation floats, flags, type and background groups, with reserved
  bytes written as zero;
- walk paths: an 8-byte header containing `Serial`, point count, `Flag` and
  `Id`, followed by X/Y/Z float triples;
- return parameters: 16 bytes each, containing four one-byte fields followed by
  three signed 32-bit arguments.

The YAML uses the PascalCase names above. Missing documented fields default to
zero. Unknown fields, out-of-range integers, non-finite floats and malformed
YAML are rejected.

## Safety limits

- YAML input: 8 MiB.
- Generated binary: 64 MiB.
- Every group record count and every walk-path point count: 65,535.
- Cancellation is checked before parsing, while sizing each group and while
  writing every variable record.
- Non-empty `Signals` currently fail closed. Empty arrays are accepted. No
  guessed signal serialization is emitted.

Synthetic fixtures verify exact offsets and sizes for every enabled record.
Adapter tests place the compiled output into a synthetic BAR/HED/PKG chain,
commit it through the transaction engine and restore the exact original bytes.
This evidence does not by itself establish retail gameplay compatibility.
