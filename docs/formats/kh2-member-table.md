# KH2 member table

Moogle Workshop implements the `memt` table independently from the public
[`03system.bin` layout](https://openkh.dev/kh2/file/type/03system.html) and the
documented legacy
[`memt` patch](https://openkh.dev/tool/GUI.ModsManager/listpatch_information.html#memt-source-example).
No third-party implementation or runtime is used.

## Binary layout

The type-2 `memt` entry begins with a little-endian version/count header. The
accepted version is 5. Each Final Mix record is 52 bytes and contains three
16-bit world/story selectors, two one-byte area fields, two signed 32-bit size
values, and 18 little-endian 16-bit member object IDs. The documented earlier
variant has 48-byte records and 16 member IDs.

Exactly seven four-byte party-index records follow the member records. Each
contains the byte indexes for player, friend 1, friend 2, and the current world
member. A table is accepted only when its complete length exactly identifies
one of the two documented record widths and includes this 28-byte trailer.

Story-flag values may include a named world. The lower ten bits contain the
flag number and the world index is added in units of 1024. When a named world
is present, the plain flag must therefore be below 1024. Unknown names and
overflow are rejected.

## Patch semantics

The YAML root accepts `MemtEntries` and `MemberIndices`. Member entries are
complete records selected by zero-based `Index`; every member array must match
the detected table variant. An index beyond the current count extends the table
with zero-initialized records, moves the original party trailer intact, and
updates the header count. The documented `FlagNegationForWorld` spelling is
accepted as an alias for `NegationFlagForWorld`.

Party-index edits are complete four-byte records selected within the fixed
range 0 through 6. Duplicate indexes, empty patches, excessive indexes, wrong
member counts, unknown fields, malformed layouts, unsupported versions,
truncation, trailing data, excessive sizes, and cancellation fail without
changing the input.

The KH2 adapter accepts this patch only for the exact top-level type-2 `memt`
entry of `03system.bin`. Multiple profile patches compose in priority order.
Archive rebuilding occurs in staging, and the HED/PKG pair is committed or
restored through the journaled transaction.
