# KH2 form level table

Status: independently specified experimental subset.

The legacy `fmlv` list patch targets the exact type-2 `fmlv` entry in
`00battle.bin`. Moogle Workshop implements this table from its documented
binary layout and does not depend on another mod manager at runtime.

## Validated binary layout

The little-endian table starts with an 8-byte header: unsigned 32-bit type `2`
and unsigned 32-bit record count. Exactly that many 8-byte records must follow;
trailing or truncated bytes reject the complete patch.

Each record contains:

| Offset | Type | Meaning |
| --- | --- | --- |
| `0x00` | two nibbles | high: form ID; low: form level |
| `0x01` | two nibbles | high: anti rate; low: growth-ability level |
| `0x02` | `u16` | ability ID |
| `0x04` | `i32` | experience requirement |

The pair `(FormId, FormLevel)` is the record identity. Duplicate identities,
invalid type values, and counts that exceed the bounded table size fail before
any staged output is created.

## Declarative patch

The YAML maps one of `Summon`, `Valor`, `Wisdom`, `Limit`, `Master`, `Final`,
or `Anti` to a sequence of records. Every record declares `FormLevel`; it may partially update `GrowthAbilityLevel`, `AntiRate`,
`Ability`, and `Experience`.

The name of the group chooses the form. `FormId` is accepted but not used, because
some mods number the forms in another way. Existing records preserve every
undeclared field, including the opposite nibble in a partially updated byte.
A new identity requires all four writable values and is appended in
deterministic form and list order. Nibble, integer, duplicate, and completeness
checks run before output is returned.

Patch input is limited to 1 MiB, output to 8 MiB, and a document to 4,096
records. Cancellation is checked while parsing and applying records. Multiple
patches compose from low to high profile priority in transaction-owned staging;
failure or cancellation leaves the installation unchanged.

## Portable package representation

```toml
[[variants.operations]]
kind = "transform"
target = { path = "00battle.bin" }

[variants.operations.recipe]
format = "bar_v1"

[[variants.operations.recipe.entries]]
selector = { by = "named", kind = 2, name = "fmlv" }
action = { kind = "list_patch", table = "kh2_form_level", source = "content/form-levels.yml", size = 96, sha256 = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef" }
```

Root form-level actions, other targets, and other BAR selectors are rejected
before staging.

## Public specifications

- [OpenKH list-patch information](https://openkh.dev/tool/GUI.ModsManager/listpatch_information.html)
- [OpenKH 00battle file layout](https://openkh.dev/kh2/file/type/00battle.html)
