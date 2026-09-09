# KH2 system-parameter table

Status: independently implemented bounded `sstm` list patch.

## Sources and scope

The field layout and legacy YAML names follow the public
[KH2 `03system.bin` format documentation](https://openkh.dev/kh2/file/type/03system.html)
and the public
[system-parameter documentation](https://openkh.dev/kh2/file/type/preferences.html).
The accepted recipe shape follows the public
[listpatch format information](https://openkh.dev/tool/GUI.ModsManager/listpatch_information.html).
The implementation does not use another manager or its runtime.

A bounded, read-only observation of user-owned installation metadata confirmed
the outer pointer table size and entry location. No game bytes were modified.
The table is accepted only for KH2 at this exact nested BAR route:

1. `03system.bin`, type-1 `pref` entry;
2. inside `pref`, type-2 `sstm` entry.

Other targets, entry names, entry kinds, or nesting routes fail before staging.

## Binary layout

The complete little-endian table is exactly 388 bytes:

| Offset | Type | Meaning |
| ---: | --- | --- |
| 0 | `u32` | pointer count, exactly `1` |
| 4 | `u32` | record pointer, exactly `8` |
| 8 | 380 bytes | the single system-parameter record |

The record contains 95 documented four-byte fields at offsets `0` through
`376`. Fields documented as integers are encoded as little-endian `i32`; all
other fields are finite little-endian `f32` values. YAML uses the exact public
field names, including the legacy `HangeRangeH` and `HangeRangeL` spellings.

The implementation validates the exact table length, count, pointer, scalar
types, finite floating-point values, and known YAML keys. The patch cannot add
a second record, resize the table, or alter the pointer header.

## Declarative patch behavior

The YAML root is one non-empty partial record. It may declare any subset of the
95 fields. Declared values replace their corresponding four bytes; omitted
fields and the complete eight-byte header remain byte-for-byte unchanged.

Multiple patches for the same route compose from low to high profile priority.
A later patch replaces only the fields it declares. This composition is applied
recursively even when the list patch is nested inside more than one BAR recipe.

## Safety and transaction boundary

- Base tables and YAML sources use the shared 8 MiB and 1 MiB limits.
- Unknown fields, empty patches, malformed scalars, non-finite floats, wrong
  headers, truncation, trailing bytes, and unsupported routes fail closed.
- Cancellation is observed before parsing, during field application, and before
  returning the rebuilt bytes.
- The patcher returns a new byte vector and never opens installation files.
- The adapter rebuilds both nested BAR levels in transaction-owned staging,
  validates the result, and installs it through the journaled HED/PKG
  transaction layer.
- Invalid input or cancellation leaves the installation unchanged.
