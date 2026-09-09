# KH1 ARD resource names

Status: independently specified, bounded implementation with synthetic tests.

The KH1 ARD resource patch changes names in the archive's existing resource
table. It does not insert, delete, resize, or reorder archive entries.

## Accepted archive layout

- the file begins with the little-endian entry count `32`;
- the count is followed by 33 little-endian absolute offsets;
- offsets are monotonic and remain inside the file;
- entry index 5 is the resource table;
- its size is a non-zero multiple of 32 bytes;
- every resource name occupies one fixed 32-byte, NUL-padded slot.

The whole input is limited to 512 MiB. Any other layout fails before staging an
installation change.

## Patch input

Each YAML document is a mapping from a zero-based slot index to a replacement
name:

```yaml
0: hero.mdls
1: hero.mset
```

The document is limited to 256 KiB and 16,384 replacements. Indexes must be
unique and refer to existing slots. Names must contain 1 to 31 non-NUL ASCII
bytes. Empty documents, duplicate or out-of-range indexes, Unicode names, and
malformed YAML are rejected.

Multiple source documents are applied in manifest order. A later document may
replace a name written by an earlier one. Cancellation is checked before
parsing, between replacements, and before returning the rebuilt bytes.

## Safety and transaction behavior

The formatter works only on caller-owned bytes. It preserves file length and
all bytes outside the selected fixed slots. The KH1 PC adapter accepts this
operation only for `kh1-final-mix`, a base `.ard` target, and an existing
validated package asset. It resolves and rebuilds in staging, then uses the
same journaled install, recovery, and exact-rollback path as other package
changes. Nested or remastered resource-table targets fail closed.

Synthetic tests cover valid replacement, source ordering, unchanged-byte
preservation, malformed headers and offsets, invalid patch input, wrong-game
and wrong-route rejection, cancellation, installation, composition, and exact
restoration.
