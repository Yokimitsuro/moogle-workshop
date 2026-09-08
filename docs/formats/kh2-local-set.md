# KH2 local-set table

Status: independently specified experimental subset.

KH2 stores the local-set table inside the `07localset.bin` BAR. The supported
PC layout selects directory position `4`. Moogle Workshop does not infer a
different entry when that position is absent or has an unexpected structure.

## Binary layout

All integers are little-endian:

| Offset | Type | Meaning |
| ---: | --- | --- |
| `0x00` | `u32` | format version; must be `1` |
| `0x04` | `u32` | record count |
| `0x08` | records | exactly `count` four-byte records |

Each record contains:

| Offset | Type | Meaning |
| ---: | --- | --- |
| `0x00` | `u16` | program ID |
| `0x02` | `u16` | map number |

Trailing bytes, duplicate program IDs, impossible lengths and unsupported
versions are rejected.

## Declarative patch

A patch is a non-empty YAML sequence of complete records:

```yaml
- ProgramId: 4865
  MapNumber: 1
- ProgramId: 4866
  MapNumber: 1
```

Unknown fields, duplicate patch IDs, out-of-range integers, malformed YAML and
more than 4,096 edits are rejected. Patch input is limited to 1 MiB and the
resulting table to 8 MiB.

An existing program ID keeps its position and receives the declared map
number. New program IDs are appended in ascending numeric order so multiple
packages compose deterministically. Multiple profile patches are applied from
low to high priority.

Validation and cancellation complete before the original table is replaced.
Any error rejects the complete profile and leaves the installation unchanged.

## Portable package representation

The typed action is nested under the exact PC selector:

```toml
[[variants.operations]]
kind = "transform"
target = { path = "07localset.bin" }

[variants.operations.recipe]
format = "bar_v1"

[[variants.operations.recipe.entries]]
selector = { by = "position", position = 4 }
action = { kind = "list_patch", table = "kh2_local_set", source = "content/localset.yml", size = 48, sha256 = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef" }
```

Root actions, other targets and other BAR selectors are deliberately
unsupported.
