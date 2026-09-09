# KH2 jigsaw table patches

Moogle Workshop supports a bounded, independent writer for the KH2 Final Mix
`15jigsaw.bin` root table. It is accepted only as the direct target of a
`kh2_jigsaw` operation; nested archive routes fail closed.

## Binary contract

The input starts with little-endian version `2` and a little-endian record
count. Exactly that many ten-byte records must follow, with no trailing bytes.
Every record contains:

| Offset | Width | YAML field |
| --- | ---: | --- |
| 0 | 1 | `Picture` |
| 1 | 1 | `Part` |
| 2 | 2 | `Text` |
| 4 | 1 | `World` |
| 5 | 1 | `Room` |
| 6 | 1 | `JigsawIdWorld` |
| 7 | 1 | `Unk07` |
| 8 | 2 | `Unk08` |

`Picture` accepts values zero through five or the names `Awakening`, `Heart`,
`Duality`, `Frontier`, `Daylight`, and `Sunset`. `World` accepts values zero
through eighteen or a documented KH2 world name. Unknown names and numeric
values outside those ranges are rejected.

## Declarative behavior

The YAML root is a non-empty sequence. `Picture` and `Part` are required and
form the record identity. Existing identities are replaced in place; new
identities append in YAML order. Other numeric fields default to zero for
compatibility with existing recipes. Duplicate identities in either the input
table or one patch are rejected.

Multiple profile patches are applied from lower to higher precedence. The
input slice remains immutable, cancellation is checked throughout parsing and
emission, and malformed or oversized data fails before installation staging.
