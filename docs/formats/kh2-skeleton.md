# KH2 skeleton table

The legacy `sklt` list patch targets the exact type-2 `sklt` list entry in
`03system.bin`. Moogle Workshop implements the documented type-1 table header
followed by fixed 8-byte records:

- unsigned 32-bit character ID;
- unsigned 16-bit primary weapon bone;
- unsigned 16-bit secondary weapon bone.

`-1` is another way to write `65535`, which means no bone.

The YAML source is a sequence selected by `CharacterId`. `Bone1` and `Bone2`
are optional for an existing character so undeclared values remain unchanged.
A new character ID may be appended in source order only when both bone values
are declared. Empty edits, duplicate IDs, unknown fields, out-of-range values,
malformed base tables and duplicate base IDs reject the complete profile before
staging.

Native packages use `table = "kh2_skeleton"`. The game adapter accepts this
recipe only for the exact `sklt` entry in `03system.bin`. Multiple patches
compose from low to high profile priority, and installation remains journaled
and recoverable through the normal package transaction.

Limits are shared with the other list patchers: 8 MiB for the base table, 1 MiB
per YAML patch and 4,096 patch records. Cancellation is checked while validating
and applying records. The parser borrows and never modifies its input buffer.
