# `.khmod` package format

Status: initial format, version `1`.

The `.khmod` format is the portable input consumed by Moogle Workshop. It is a
ZIP archive with a strict declarative manifest. Installing a package must not
require extracting the whole game or unpacking the whole mod to a temporary
directory.

## Goals

- Work across every supported Kingdom Hearts game through game adapters.
- Stream payloads directly into the transaction staging area.
- Detect malformed, ambiguous, oversized, and tampered packages before commit.
- Keep ordinary mods declarative: packages cannot execute arbitrary scripts.
- Allow one package to provide variants for different games, editions, stores,
  and builds.

## Archive layout

```text
example.khmod
├── khmod.toml
├── content/
│   ├── common/...
│   └── kh2/...
└── media/
    ├── icon.png
    └── preview.webp
```

Rules:

- `khmod.toml` is required at the archive root and encoded as UTF-8.
- Payload files live under `content/` and must be referenced by the manifest.
- Optional presentation images live under `media/` and may be PNG, JPEG, or
  WebP files.
- Directory entries are optional. Symbolic links and other special entries are
  rejected.
- Entry names use `/`, are relative, and cannot contain traversal components.
- Entry names must also be unique when compared case-insensitively, so a
  package behaves consistently on Windows, Linux, and macOS.
- Unreferenced payloads and files outside the allowed layout are rejected.

## Manifest

The manifest uses TOML and rejects unknown fields. A minimal example is:

```toml
format_version = 1
id = "org.example.kh2-textures"
name = "Example textures"
version = "1.2.0"
authors = ["Example author"]
description = "Optional human-readable description"

[[variants]]
id = "kh2-pc"
games = ["kh2-final-mix"]
editions = ["pc-hd-1.5-2.5"]
stores = ["steam"]

[[variants.operations]]
kind = "replace"
target = { path = "image/en/menu/example.bin" }
source = "content/kh2/example.bin"
size = 4096
sha256 = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef"
```

Top-level fields:

| Field | Required | Meaning |
| --- | --- | --- |
| `format_version` | yes | Package format version; currently `1`. |
| `id` | yes | Stable, validated mod identifier. |
| `name` | yes | Display name. |
| `version` | yes | Semantic version. |
| `authors` | yes | Non-empty author list. |
| `description` | no | Plain-text description. |
| `license` | no | SPDX expression or user-facing license identifier. |
| `dependencies` | no | Required mod IDs with optional version ranges. |
| `conflicts` | no | Explicitly incompatible mod IDs. |
| `variants` | yes | One or more game-targeted operation sets. |

Dependency example:

```toml
[[dependencies]]
id = "org.example.base-pack"
requirement = ">=2.0.0, <3.0.0"
optional = false
```

## Variants

Each variant declares its compatibility selectors:

| Field | Required | Meaning |
| --- | --- | --- |
| `id` | yes | Unique identifier inside this package. |
| `games` | yes | Non-empty list of stable game IDs understood by adapters. |
| `editions` | no | Release or collection selectors; empty lets the adapter decide. |
| `stores` | no | Distribution selectors such as `steam` or `epic`. |
| `builds` | no | Exact adapter-defined build fingerprints. |
| `operations` | yes | Ordered declarative changes for this variant. |

The manager asks the matching game adapter whether a variant is compatible
with the detected installation. Package metadata alone never grants permission
to modify an unknown build.

## Operations

Version 1 supports:

- `replace`: replace an existing logical game target with one payload.
- `add`: add one payload at a logical game target supported by the adapter.
- `remove`: remove a logical target through the transaction system.

Payload operations require `source`, `size`, and `sha256`. `remove` does not
accept a payload. The `target` is a normalized logical path, not necessarily a
literal operating-system path:

```toml
target = { path = "image/en/menu/example.bin" }
```

An adapter-owned opaque target is also supported for resources that cannot be
represented as paths:

```toml
target = { namespace = "example-table", key = "entry-0042" }
```

The core planner turns these declarations into a deterministic patch plan. A
game adapter is responsible for translating logical targets into changes for a
specific verified installation.

## Validation and streaming

Opening a package performs structural validation without extracting it:

1. Check archive size and entry count limits.
2. Validate entry names, types, compression methods, and case collisions.
3. Read and validate `khmod.toml`.
4. Cross-check every manifest payload against the archive.
5. Reject hidden payloads and unsupported files.

Before commit, every referenced payload is streamed from the archive into the
transaction staging area while its byte count and SHA-256 digest are verified.
A failed size or digest check invalidates the transaction; staged data must
never be committed to the game.

No API requires a full package extraction. Implementations should also avoid
loading large payloads entirely into memory.

## Default safety limits

The current reader defaults are:

| Limit | Value |
| --- | ---: |
| Archive file size | 8 GiB |
| Archive entries | 50,000 |
| Manifest size | 1 MiB |
| One uncompressed entry | 4 GiB |
| Total uncompressed data | 16 GiB |
| Compression ratio | 500:1 |

Limits are defense-in-depth against resource exhaustion and ZIP bombs. They
may become configurable later, but relaxing them must remain an explicit user
or policy decision.

Only stored and Deflate-compressed entries are accepted in version 1.

### Presentation reading

The desktop reads plain-text description and optional artwork without extracting
payloads or the game. media/icon.png (also .jpg/.jpeg/.webp) is the small icon;
up to three other raster files under media/ are previews. Image MIME type comes
from its signature, not its filename. Header dimensions are bounded before
passing bytes to the webview; browser decoding failures fall back to a generic
icon. SVG, HTML and remote image URLs are not displayed.

Limits: 2 MiB and two million pixels per icon; 2 MiB and eight million pixels
per preview; 8192 pixels per dimension. One request attempts at most 16 image
reads and 8 MiB of declared media. Previews are loaded only when the user selects
or focuses a mod; offscreen icons are loaded lazily. Presentation metadata does
not become a patch operation and does not grant script execution.

The icon byte cap matches previews so bounded community icons (for example a
1024×1024 PNG of about 1.7 MB) are not silently dropped. Importer and reader share
the same icon limit. The webview generates aspect-preserving thumbnails capped
at 128×128 before caching icons; full-size gallery previews remain separate.
Icons and previews are separate: a missing/invalid icon uses the generic glyph,
never a gallery preview. Reimport is required to recover an original icon omitted
by an older importer. Repository cache revision media2 avoids reusing that older
archive; the previous archive and existing profile selections are preserved.

The desktop extracts the importer's strict, trailing v1 attribution from the
description into a separate HTTPS repository link. Invalid/unrecognized text
remains plain text; arbitrary description links are not automatically opened.
The game badge is derived from variant game IDs, not names or descriptions.
Technical details load declared targets in pages of at most 100 with a bounded
scroll area (including named or opaque targets and replace/add/remove labels).
This reads only the validated manifest, never payloads or installed game files,
and does not indicate that a declared change has been applied.

## Trust model

- A valid digest proves payload integrity relative to the manifest; it does not
  prove who created the mod.
- Package signing and trusted publisher identities are intentionally deferred.
- The manager does not run binaries or scripts supplied by ordinary packages.
- Installation always goes through staging, validation, backup, commit, and
  rollback boundaries defined by the transaction engine.

## Compatibility evolution

Readers reject unsupported `format_version` values and unknown fields. Any
backward-incompatible change requires a new format version. New optional
capabilities should be introduced only when older readers can reject them
safely and the behavior is covered by synthetic fixtures.
