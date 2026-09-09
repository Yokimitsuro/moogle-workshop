# KH2 weapon-entity table

Moogle Workshop implements this table independently from public format and
manifest documentation. The primary references are the public
[`03system.bin` layout](https://openkh.dev/kh2/file/type/03system.html) and the
documented legacy [`went` patch](https://openkh.dev/tool/GUI.ModsManager/listpatch_information.html#went-source-example).
No third-party implementation or runtime is used.

## Binary layout

The type-2 `went` entry starts with 70 consecutive little-endian 32-bit
pointers. Each non-zero pointer is an offset measured in four-byte words from
the start of the entry. The pointers refer to 24 unique, contiguous weapon
sets and multiple pointer slots may alias the same set.

Each weapon set contains:

| Word | Meaning |
|---:|---|
| 0 | set size in words, including this size word |
| 1.. | little-endian 32-bit object IDs |

Read-only inspection of a user-owned PC installation confirmed a 3,828-byte
entry with 70 pointer slots, 63 non-zero pointers, and 24 unique contiguous
sets. It also confirmed that the offsets are expressed in four-byte words.
The implementation does not retain or distribute any inspected game bytes.

## Patch semantics

The legacy YAML maps documented set names to maps of zero-based indexes and
object IDs. Existing indexes may be replaced. New indexes must append
sequentially without gaps; inserting into the middle or creating a sparse set
is rejected. `Ping` is accepted as the documented alias for the same set as
`Mulan`, but both names cannot occur in one patch.

After a set grows, the complete table is rebuilt deterministically and every
pointer that referenced an old set offset is relocated. Zero pointers and all
existing aliases are preserved. Omitted sets and object IDs remain unchanged.

The reader requires exactly 70 pointer slots, exactly 24 unique non-zero set
offsets, the first set immediately after the pointer table, aligned and
contiguous sets, and an exact end at the input boundary. Unknown set names,
duplicate or aliased sets, duplicate indexes, empty edits, sparse additions,
truncation, invalid offsets, trailing bytes, excessive sizes, and cancellation
all fail without changing the input.

The KH2 adapter accepts this patch only for the exact top-level type-2 `went`
entry of `03system.bin` and only for a KH2 profile. Archive rebuilding happens
in staging and the HED/PKG pair is committed or rolled back through the normal
journaled transaction.
