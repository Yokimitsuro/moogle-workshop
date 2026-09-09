# KH2 area-info table

Moogle Workshop implements the `arif` table independently from the public
[`03system.bin` layout](https://openkh.dev/kh2/file/type/03system.html) and the
documented legacy
[`arif` patch](https://openkh.dev/tool/GUI.ModsManager/listpatch_information.html#arif-source-example).
No third-party implementation or runtime is used.

## Binary layout

The type-2 `arif` entry starts with two little-endian 32-bit values: version 1
and a fixed count of 19 worlds. Nineteen four-byte pointers follow. Each pointer
contains a 16-bit area count and a 16-bit absolute byte offset to that world's
block. World blocks follow in the documented world order.

Each area record is exactly 64 bytes: flags; signed reverb and two sound-effect
bank values; eight field/battle BGM pairs; voice and navigation-map item IDs;
one command byte; and eleven reserved bytes. Input is accepted only when all
pointers describe contiguous, non-overlapping blocks and the final block ends
at the exact table length.

## Patch semantics

The YAML root maps documented world names to zero-based area indexes. Each area
value is a partial record. Omitted fields and zero-valued legacy numeric fields
preserve the existing bytes. `Flags` accepts a numeric value containing only
the five documented bits, a comma-separated list, or a YAML list containing
`IsKnownArea`, `IndoorArea`, `Monochrome`, `NoShadow`, and `HasGlow`.

`Bgms` may update the first one through eight pairs. `Reserved: []` clears the
eleven reserved bytes, matching the documented form; an explicit reserved
array must contain exactly eleven bytes. An index beyond the current count
extends only that world with zero-initialized records. All later absolute
pointers are recalculated before the output is returned.

Unknown worlds, duplicate normalized worlds, duplicate indexes, unknown fields
or flag bits, ambiguous array lengths, malformed pointers, unsupported headers,
truncation, trailing data, excessive growth, and cancellation fail without
changing the input.

The KH2 adapter accepts this patch only for the exact top-level type-2 `arif`
entry of `03system.bin`. Multiple profile patches compose in priority order.
Archive rebuilding occurs in staging, and the HED/PKG pair is committed or
restored through the journaled transaction.
