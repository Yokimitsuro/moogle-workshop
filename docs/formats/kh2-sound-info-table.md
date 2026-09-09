# KH2 sound-info table

Moogle Workshop implements this table independently from the public binary and
manifest documentation. The primary references are the public
[`12soundinfo.bar` layout](https://openkh.dev/kh2/file/type/12soundinfo.html),
the public [BAR layout](https://openkh.dev/kh2/file/type/bar.html), and the
documented legacy [`soundinfo` patch](https://openkh.dev/tool/GUI.ModsManager/listpatch_information.html#soundinfo-source-example).
No third-party implementation or runtime is used.

## Binary layout

Each type-2 world entry in `12soundinfo.bar` is an independent table:

| Offset | Size | Meaning |
|---:|---:|---|
| 0 | 4 | little-endian entry count |
| 4 | `count * 24` | fixed sound-info records |

Each record contains twelve consecutive little-endian 16-bit words:
`Reverb`, `Rate`, `EnvironmentWAV`, `EnvironmentSEB`,
`EnvironmentNUMBER`, `EnvironmentSPOT`, `FootstepWAV`, `FootstepSORA`,
`FootstepDONALD`, `FootstepGOOFY`, `FootstepWORLDFRIEND`, and
`FootstepOTHER`.

Read-only inspection of a user-owned PC installation confirmed that every
world payload has the exact `4 + count * 24` length and uses the documented
two-character world names in a type-2 BAR entry. The implementation does not
retain or distribute any inspected game bytes.

## Patch semantics

The legacy YAML is a sequence selected by `Index`. Existing records support
partial edits and preserve every omitted word. Values from `-32768` through
`65535` are accepted so documented negative sentinels and unsigned identifiers
have the same exact 16-bit representation.

New records must append without gaps and declare every field exposed by the
legacy manifest format. `EnvironmentSPOT` is not exposed by that legacy format;
for a new record it defaults to the observed `0xffff` no-value sentinel. A
native package may declare it explicitly. Duplicate indexes, empty edits,
unknown fields, out-of-range words, truncated tables, trailing bytes, excessive
sizes, and cancellation all fail before the original input is changed.

The KH2 adapter accepts this patch only for `12soundinfo.bar`, only at the
top-level type-2 entries whose names are documented two-character KH2 world
codes, and only for a KH2 profile. Archive rebuilding happens in staging and
the HED/PKG pair is committed or rolled back through the normal journaled
transaction.
