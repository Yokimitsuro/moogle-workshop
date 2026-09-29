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
| 2 | `i16 Id` |
| 4 | non-negative `i16` entity count |
| 6 | non-negative `i16` event-activator count |
| 8 | non-negative `i16` walk-path count |
| 10 | non-negative `i16` return-parameter count |
| 12 | non-negative `i16` signal count |
| 14 | zero padding |
| 16 | 12 reserved zero bytes |
| 28 | four `u8` teleport fields: Place, Door, World, Unknown |
| 32 | `u32 Unk20` |
| 36 | `u32 Unk24` |
| 40 | four reserved zero bytes |

Records follow in this order:

- entities: 64 bytes each, containing a signed 32-bit object ID, six position
  and rotation floats, byte spawn flags, signed serial and command fields,
  signed 32-bit arguments, and reserved zeros;
- event activators: 64 bytes each, containing signed 16-bit shape and option,
  nine position, scale and rotation floats, signed flags and type, byte
  background groups, and reserved zeros;
- walk paths: an 8-byte header containing signed 16-bit `Serial` and point
  count, byte `Flag` and `Id`, and a reserved word, followed by X/Y/Z floats;
- return parameters: 16 bytes each, containing four one-byte fields followed by
  three signed 32-bit arguments.
- signals: 8 bytes each, containing `SignalId` and `Argument` as unsigned
  16-bit values followed by `Action` and the three explicitly named padding
  bytes.

The YAML uses the PascalCase names above. Missing documented fields default to
zero. Repeated known fields in a top-level group use the last value, matching
legacy manifests that override an earlier group identifier in place. Nested
records remain strict: duplicate nested fields, unknown fields, out-of-range
integers, non-finite floats and malformed YAML are rejected.

## Safety limits

- YAML input: 8 MiB.
- Generated binary: 64 MiB.
- Every group record count and every walk-path point count: 32,767.
- Cancellation is checked before parsing, while sizing each group and while
  writing every variable record.
- Signal records are validated declaratively and emitted only with their exact
  documented eight-byte layout.

Synthetic fixtures verify exact offsets and sizes for every enabled record.
Adapter tests place the compiled output into a synthetic BAR/HED/PKG chain,
commit it through the transaction engine and restore the exact original bytes.
This evidence does not by itself establish retail gameplay compatibility.
