# KH2 synthesis tables

Status: independently implemented, bounded binary and YAML support.

The three supported tables are existing `Synthesis` entries in `mixdata.bar`:

| Entry | Patch type | Identity | Record bytes |
| --- | --- | --- | ---: |
| `reci` | `recipe` | `Id` | 32 |
| `cond` | `condition` | `TextId` | 12 |
| `leve` | `level` | `Title` | 12 |

Each table starts with a 16-byte header containing its exact magic, version 2,
a signed non-negative record count, and zero padding. The reader rejects an
unexpected magic or version, negative or excessive counts, duplicate original
identities, trailing data, and arithmetic or output-size overflow.

Patch input is a bounded YAML sequence. Every item must provide the identity
field for its table. Unknown fields, duplicate patch identities, and values
outside the declared integer or enum range fail the complete patch. A matching
record is replaced in place and a new identity is appended in source order.
These are complete-record formats: fields omitted from an item use the binary
format's zero or default enum value rather than preserving the old field.

The recipe `Unlock` field accepts `Recipe`, `FreeDevelopment1`,
`FreeDevelopment2`, and `FreeDevelopment3` or their numeric values 0 through 3.
Condition `Type` accepts `Item` or `ShopUpgrade`, and `ItemCollect` accepts
`Stack` or `Unique`; their numeric values 0 and 1 are also accepted.

Multiple declarative sources are applied in manifest order, so a later source
may replace a record produced by an earlier source. Cancellation is checked
before parsing, while validating records, while applying edits, and while
encoding output. The adapter accepts these patches only for the exact `reci`,
`cond`, or `leve` entry of `mixdata.bar` and commits the rebuilt container
through the normal journaled HED/PKG transaction.
