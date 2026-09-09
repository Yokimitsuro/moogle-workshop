# KH2 place tables

Moogle Workshop implements the documented localized KH2 place-table records
independently. A `place.bin` file is a BAR whose type-2 world entries contain a
flat sequence of four-byte records:

| Offset | Width | Field |
| --- | ---: | --- |
| `0x00` | 2 | Message ID, little-endian |
| `0x02` | 2 | Reserved/padding value, little-endian |

The accepted legacy YAML is a non-empty sequence of complete message edits:

```yaml
- Index: 0
  MessageId: 1234
  Padding: 0
```

`Index` and `Padding` retain their legacy zero defaults when omitted;
`MessageId` is required. Existing indexes are replaced. A higher index grows
only the selected world table and fills intermediate records with zeroes.
Duplicate or negative indexes, unknown fields, malformed tables, excessive
growth, and oversized inputs are rejected before an output is returned.

The PC adapter accepts this patch only inside a top-level type-2 world entry of
`msg/{language}/place.bin`, where the language is one of the documented package
codes (`jp`, `us`, `fr`, `gr`, `it`, or `sp`) and the entry name is a documented
two-byte world code. Root-table and nested-container variants fail closed.

Patches compose in profile priority order in staging. Cancellation returns no
output, installation uses the journaled HED/PKG transaction, and rollback
restores the exact original pair.
