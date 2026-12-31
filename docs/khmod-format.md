# `.khmod` package format

Status: version `5`. The reader accepts versions `1` to `5`:

| Version | What it added |
|---|---|
| `1` | Whole files: `replace`, `add` and `remove` |
| `2` | Recipes for archives, patches of tables, and `partition` |
| `3` | Groups of operations that the player can turn on and off |
| `4` | `copy_original`, copies of other files of the same game |
| `5` | Several patches of one entry, and groups that change the same file as the operations before them |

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
| `format_version` | yes | Package format version: `1` for simple operations, `2` for archive recipes and partitioned paths, `3` for optional operation groups, `4` for copies of files of the game, `5` for options that replace other changes and entries with several patches, or `6` for options that exclude each other and dependencies with their address. |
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

Since version 6, a dependency may have a `url` with the page of the other mod, such as
`url = "https://github.com/author/base"`. It must be HTTPS. If the player does not have that mod and its page is
on GitHub, the application asks whether to add it from there.

## Variants

Each variant declares its compatibility selectors:

| Field | Required | Meaning |
| --- | --- | --- |
| `id` | yes | Unique identifier inside this package. |
| `games` | yes | Non-empty list of stable game IDs understood by adapters. |
| `editions` | no | Release or collection selectors; empty lets the adapter decide. |
| `stores` | no | Distribution selectors such as `steam` or `epic`. |
| `builds` | no | Exact adapter-defined build fingerprints. |
| `operations` | no | Ordered declarative changes always enabled with this variant. |
| `optional_groups` | no | Version-3 operation groups enabled independently by each profile. |

The manager asks the matching game adapter whether a variant is compatible
with the detected installation. Package metadata alone never grants permission
to modify an unknown build.

Version 3 may keep independently selectable changes in a named group:

```toml
[[variants.optional_groups]]
id = "extra-audio"
name = "Extra audio"

[[variants.optional_groups.operations]]
kind = "replace"
target = { path = "sound/extra.bin" }
source = "content/extra.bin"
size = 4096
sha256 = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef"
```

Groups are disabled by default and the enabled group IDs are stored in the
profile, not baked into or removed from the package. The complete package is
still structurally checked and every payload is verified before a plan is
returned. Group IDs are unique within a variant, groups cannot be empty, and a
target cannot appear more than once across required and optional operations.

Since version 5, a group may repeat targets of the operations before it, but not its own. The
required operations go first and then the enabled groups, in the order of the package, so the
last one is used. This is how one of several colours replaces the initial one.

Since version 6, a group may have `only_one_of`, with a text such as `only_one_of = "Opening song"`. A
profile turns on one of the groups with the same text, or none.

A variant must contain at least one required operation or optional group.

## Operations

All versions support:

- `replace`: replace an existing logical game target with one payload.
- `add`: add one payload at a logical game target supported by the adapter.
- `remove`: remove a logical target through the transaction system.

Since version 2:

- `transform`: rebuild an existing archive from a bounded declarative recipe.
- `list_patch`: patch one table that is a whole file of the game, such as `00objentry.bin`,
  with one YAML file. `list_patch_set` does the same with several files, in order.
- an optional `partition` on path targets when an adapter must disambiguate
  the same logical path across multiple storage containers.

Since version 4:

- `copy_original`: replace the target with another original file of the same game. Its
  `source` is a target, not a file of the package. It also works inside a recipe.

Payload operations require `source`, `size`, and `sha256`. `remove` and `copy_original` do
not accept a payload. The `target` is a normalized logical path, not necessarily a
literal operating-system path:

```toml
target = { path = "image/en/menu/example.bin" }
```

Any operation may declare `if_target_exists = true`. This condition permits the
selected adapter to skip only that operation when the logical target is absent
from the verified installation. It does not permit malformed, ambiguous or
unsupported targets, and omitted fields retain the strict default of `false`.

A partitioned path remains the same logical asset but restricts lookup to one
adapter-owned storage partition:

```toml
target = { path = "image/en/menu/example.bin", partition = "kh2_fifth" }
```

Partitions are portable identifiers, not filesystem paths. The game adapter
must recognize the exact partition for the selected game and find the asset
there; otherwise it rejects the whole plan before staging. An unpartitioned
path retains normal unique-path lookup.

An adapter-owned opaque target is also supported for resources that cannot be
represented as paths:

```toml
target = { namespace = "example-table", key = "entry-0042" }
```

The core planner turns these declarations into a deterministic patch plan. A
game adapter is responsible for translating logical targets into changes for a
specific verified installation.

An ordered top-level list-patch set carries multiple independently verified
declarative sources without losing author order. The currently supported use is
the KH1 ARD resource-name table:

```toml
[[variants.operations]]
kind = "list_patch_set"
target = { path = "room.ard" }
table = "kh1_ard_resource"
sources = [
  { source = "content/base.yml", size = 14, sha256 = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef" },
  { source = "content/override.yml", size = 18, sha256 = "abcdef0123456789abcdef0123456789abcdef0123456789abcdef0123456789" },
]
```

Each YAML source maps a zero-based existing slot to a 1-to-31-byte non-NUL
ASCII resource name. Later sources override earlier declarations for the same
slot. Empty source sets and unverified table kinds are rejected. See
[KH1 ARD resources](formats/kh1-ard-resource.md).

An archive recipe selects entries by zero-based directory position or by an
exact numeric kind and one-to-four-byte ASCII name. Actions are a verified
payload replacement, a supported structured list patch, a structured message
patch, a typed spawnpoint compilation, an ordered area-script patch, an ordered
synthesis-table patch, or another bounded recipe. The package reader
limits nesting to 16 levels, limits the recursive entry count to 65,536, rejects
duplicate selectors in one parent, and verifies every leaf payload. For example:

```toml
[[variants.operations]]
kind = "transform"
target = { path = "example.ard" }

[variants.operations.recipe]
format = "bar_v1"

[[variants.operations.recipe.entries]]
selector = { by = "position", position = 1 }
action = { kind = "replace", source = "content/entry.bin", size = 7, sha256 = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef" }
```

`bar_v1` represents the normal Default BAR header. `bar_v1_player` and
`bar_v1_raw` retain the same directory format but declare the header used when a
compatible adapter must create a missing nested BAR in staging. Existing BARs
always preserve their parsed header. Creation accepts only exact named entries
whose complete contents can be produced without reading a base payload;
structured patches never create a missing base implicitly.

An IMGZ image-container recipe uses `format = "imgz"`. It accepts only
zero-based position selectors with verified `replace` payloads. Existing slots
are replaced in place, an entry at the exact current image count is appended,
and sparse indexes are rejected. Untouched IMGD entries are preserved
byte-for-byte. See [KH2 IMGD, FAC, and IMGZ](formats/kh2-imgd-fac.md).

A BBS ARC recipe uses an exact entry name:

```toml
[[variants.operations]]
kind = "transform"
target = { path = "arc/example.arc", partition = "bbs_first" }

[variants.operations.recipe]
format = "bbs_arc"

[[variants.operations.recipe.entries]]
selector = { by = "name", name = "example.bin" }
action = { kind = "replace", source = "content/example.bin", size = 7, sha256 = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef" }
```

Names are 1 to 16 printable ASCII bytes and cannot contain path separators.
Actions are verified replacements or another `bbs_arc` transform. Missing names
append at the end; existing order and untouched entries remain stable. Duplicate
selectors, malformed containers and linked-entry replacements are rejected. See
[BBS ARC containers](formats/bbs-arc.md).

The first executable structured list action is a KH2 treasure-table patch:

```toml
[[variants.operations.recipe.entries]]
selector = { by = "named", kind = 2, name = "trsr" }
action = { kind = "list_patch", table = "kh2_treasure", source = "content/treasures.yml", size = 19, sha256 = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef" }
```

The YAML maps an existing treasure ID to one or more optional fields:
`Id`, `ItemId`, `Type`, `World`/`WorldId`, `Room`/`RoomIndex`,
`RoomChestIndex`, `EventId`, and `OverallChestIndex`. `Id`, when present, must
match the numeric map key. Missing fields preserve their original bytes. A new
record requires an explicit matching `Id` and is appended with zero defaults.
IDs may not
be duplicated.

A KH2 command patch is restricted to the exact `cmd` list entry of
`03system.bin`:

```toml
[[variants.operations.recipe.entries]]
selector = { by = "named", kind = 2, name = "cmd" }
action = { kind = "list_patch", table = "kh2_command", source = "content/commands.yml", size = 96, sha256 = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef" }
```

The bounded YAML applies partial edits by command ID. Existing records retain
their original order and undeclared bytes; validated new IDs are appended in
source order. See [KH2 command table](formats/kh2-command.md).

Each table has its own page in [`formats/`](formats/), and works in the same way: a name for
`table`, and the entry where it can be used. `kh2_shop`, for example, patches the
[shops](formats/kh2-shop-table.md). A table without a page makes the adapter reject the
complete plan before staging.

A KH2 skeleton patch is restricted to the exact `sklt` list entry of
`03system.bin`:

```toml
[[variants.operations.recipe.entries]]
selector = { by = "named", kind = 2, name = "sklt" }
action = { kind = "list_patch", table = "kh2_skeleton", source = "content/skeleton.yml", size = 48, sha256 = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef" }
```

The bounded YAML applies partial edits by character ID. Existing records retain
their order and undeclared bone values. New IDs require both bone values and are
appended in source order. See [KH2 skeleton table](formats/kh2-skeleton.md).

A KH2 form-level patch is restricted to the exact `fmlv` list entry of
`00battle.bin`:

```toml
[[variants.operations.recipe.entries]]
selector = { by = "named", kind = 2, name = "fmlv" }
action = { kind = "list_patch", table = "kh2_form_level", source = "content/form-levels.yml", size = 96, sha256 = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef" }
```

The bounded YAML applies partial edits by form and level. Existing records
preserve undeclared fields and packed nibbles; complete validated new records
append in deterministic order. See
[KH2 form level table](formats/kh2-form-level-table.md).

A KH2 enemy level-parameter patch is restricted to the exact `lvpm` list entry
of `00battle.bin`:

```toml
[[variants.operations.recipe.entries]]
selector = { by = "named", kind = 2, name = "lvpm" }
action = { kind = "list_patch", table = "kh2_level_params", source = "content/lvpm.yml", size = 96, sha256 = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef" }
```

The bounded YAML partially edits one of the fixed zero-based levels `0..98`.
It cannot extend the table, and every undeclared field preserves its original
bytes. See [KH2 enemy level parameters](formats/kh2-level-params-table.md).

A KH2 character level-up patch is restricted to the exact `lvup` list entry
of `00battle.bin`:

```toml
[[variants.operations.recipe.entries]]
selector = { by = "named", kind = 2, name = "lvup" }
action = { kind = "list_patch", table = "kh2_level_up", source = "content/lvup.yml", size = 128, sha256 = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef" }
```

The bounded YAML partially edits levels 2 through 100 in one of thirteen
fixed character blocks. It cannot alter pointers, resize blocks, or change
undeclared fields. See [KH2 character level-up table](formats/kh2-level-up-table.md).

A KH2 event bonus patch is restricted to the exact `bons` list entry of
`00battle.bin`:

```toml
[[variants.operations.recipe.entries]]
selector = { by = "named", kind = 2, name = "bons" }
action = { kind = "list_patch", table = "kh2_bonus", source = "content/bons.yml", size = 128, sha256 = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef" }
```

The bounded YAML partially edits records by reward and character identity.
Existing records preserve undeclared bytes; complete validated new identities
append in deterministic order. See
[KH2 event bonus table](formats/kh2-bonus-table.md).

A KH2 prize/drop patch is restricted to the exact `przt` list entry of
`00battle.bin`:

```toml
[[variants.operations.recipe.entries]]
selector = { by = "named", kind = 2, name = "przt" }
action = { kind = "list_patch", table = "kh2_prize", source = "content/przt.yml", size = 128, sha256 = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef" }
```

The bounded YAML partially edits existing prize IDs while retaining undeclared
bytes. Complete new IDs append in deterministic numeric order. See
[KH2 prize table](formats/kh2-prize-table.md).

A KH2 world battle-level patch is restricted to the exact `btlv` list entry of
`00battle.bin`:

```toml
[[variants.operations.recipe.entries]]
selector = { by = "named", kind = 2, name = "btlv" }
action = { kind = "list_patch", table = "kh2_battle_level", source = "content/btlv.yml", size = 128, sha256 = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef" }
```

The bounded YAML partially edits existing battle-level IDs while retaining
undeclared world values and padding. Complete new IDs append in deterministic
numeric order. See
[KH2 battle-level table](formats/kh2-battle-level-table.md).

A KH2 magic patch is restricted to the exact `magc` list entry of
`00battle.bin`:

```toml
[[variants.operations.recipe.entries]]
selector = { by = "named", kind = 2, name = "magc" }
action = { kind = "list_patch", table = "kh2_magic", source = "content/magc.yml", size = 128, sha256 = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef" }
```

The bounded YAML selects records by `(Id, Level, World)`, partially edits
existing records while preserving omitted fields and padding, and appends only
complete new records in deterministic key order. See
[KH2 magic table](formats/kh2-magic-table.md).

A KH2 limit patch is restricted to the exact `limt` list entry of
`00battle.bin`:

```toml
[[variants.operations.recipe.entries]]
selector = { by = "named", kind = 2, name = "limt" }
action = { kind = "list_patch", table = "kh2_limit", source = "content/limt.yml", size = 128, sha256 = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef" }
```

The bounded YAML selects records by
`(Id, Character, Summon, Group, World)`, partially edits existing records
while preserving omitted fields and padding, and appends only complete new
records in deterministic key order. See
[KH2 limit table](formats/kh2-limit-table.md).

A KH2 voice patch is restricted to the exact `vtbl` list entry of
`00battle.bin`:

```toml
[[variants.operations.recipe.entries]]
selector = { by = "named", kind = 2, name = "vtbl" }
action = { kind = "list_patch", table = "kh2_voice", source = "content/vtbl.yml", size = 128, sha256 = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef" }
```

The bounded YAML selects records by `(CharacterId, Id)`, partially edits
existing records while preserving omitted fields, requires exactly five voice
pairs when `Voices` is declared, and appends only complete new records in
deterministic key order. See
[KH2 voice table](formats/kh2-voice-table.md).

A KH2 enemy-parameter patch is restricted to the exact `enmp` list entry of
`00battle.bin`:

```toml
[[variants.operations.recipe.entries]]
selector = { by = "named", kind = 2, name = "enmp" }
action = { kind = "list_patch", table = "kh2_enemy_params", source = "content/enmp.yml", size = 128, sha256 = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef" }
```

The bounded YAML selects records by `Id`, partially edits existing records
while preserving omitted fields and health slots, and appends only complete new
records in deterministic ID order. See
[KH2 enemy parameters](formats/kh2-enemy-params-table.md).

A KH2 system-parameter patch is restricted to the exact nested route from the
type-1 `pref` entry of `03system.bin` to its type-2 `sstm` entry:

```toml
[[variants.operations.recipe.entries]]
selector = { by = "named", kind = 1, name = "pref" }
action = { kind = "transform", recipe = { format = "bar_v1", entries = [{ selector = { by = "named", kind = 2, name = "sstm" }, action = { kind = "list_patch", table = "kh2_system_params", source = "content/sstm.yml", size = 128, sha256 = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef" } }] } }
```

The bounded YAML is one partial edit of the fixed 380-byte system record.
Declared fields replace their four-byte values while the header and every
omitted field remain unchanged. The table cannot grow. See
[KH2 system parameters](formats/kh2-system-params-table.md).

A KH2 movement-ability patch is restricted to the exact nested route from the
type-1 `pref` entry of `03system.bin` to its type-2 `fmab` entry:

```toml
[[variants.operations.recipe.entries]]
selector = { by = "named", kind = 1, name = "pref" }
action = { kind = "transform", recipe = { format = "bar_v1", entries = [{ selector = { by = "named", kind = 2, name = "fmab" }, action = { kind = "list_patch", table = "kh2_fmab", source = "content/fmab.yml", size = 128, sha256 = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef" } }] } }
```

Sequential YAML replaces complete records from index zero, while the bounded
`Entries` mapping selects explicit indexes. Missing values in a selected record
use zero defaults and the fixed table cannot grow. See
[KH2 movement abilities](formats/kh2-fmab-table.md).

A KH2 party-parameter patch is restricted to the exact nested route from the
type-1 `pref` entry of `03system.bin` to its type-2 `prty` entry:

```toml
[[variants.operations.recipe.entries]]
selector = { by = "named", kind = 1, name = "pref" }
action = { kind = "transform", recipe = { format = "bar_v1", entries = [{ selector = { by = "named", kind = 2, name = "prty" }, action = { kind = "list_patch", table = "kh2_party_params", source = "content/prty.yml", size = 128, sha256 = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef" } }] } }
```

The bounded YAML selects documented characters by name and partially edits
their fixed 52-byte records while preserving the 70-slot pointer table and all
aliases. Null character slots and malformed layouts fail closed. See
[KH2 party parameters](formats/kh2-party-params-table.md).

A KH2 player-parameter patch is restricted to the exact type-2 `plrp` entry of
`00battle.bin`:

```toml
[[variants.operations.recipe.entries]]
selector = { by = "named", kind = 2, name = "plrp" }
action = { kind = "list_patch", table = "kh2_player_params", source = "content/plrp.yml", size = 128, sha256 = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef" }
```

Records are selected by `(Character, Id)`. Existing records preserve omitted
fields and reserved bytes; complete new records append deterministically. See
[KH2 player parameters](formats/kh2-player-params-table.md).

A KH2 attack-parameter patch is restricted to the exact `atkp` list entry of
`00battle.bin`:

```toml
[[variants.operations.recipe.entries]]
selector = { by = "named", kind = 2, name = "atkp" }
action = { kind = "list_patch", table = "kh2_attack_params", source = "content/atkp.yml", size = 128, sha256 = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef" }
```

The bounded YAML selects records by `(Id, SubId)`, partially edits existing
records while preserving omitted bytes, and appends only complete new records
in deterministic key order. Documented attack flags and kinds accept symbolic
names; unknown bits fail closed. See
[KH2 attack parameters](formats/kh2-attack-params-table.md).

A KH2 sound-info patch is restricted to a documented world entry of
`12soundinfo.bar`:

```toml
[[variants.operations.recipe.entries]]
selector = { by = "named", kind = 2, name = "zz" }
action = { kind = "list_patch", table = "kh2_sound_info", source = "content/sound.yml", size = 128, sha256 = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef" }
```

The bounded YAML selects records by `Index`, partially edits existing records,
and appends only complete sequential records. Omitted words are preserved and
multiple profile patches compose from low to high priority. See
[KH2 sound info](formats/kh2-sound-info-table.md).

A KH2 weapon-entity patch is restricted to the exact top-level `went` list
entry of `03system.bin`:

```toml
[[variants.operations.recipe.entries]]
selector = { by = "named", kind = 2, name = "went" }
action = { kind = "list_patch", table = "kh2_went", source = "content/went.yml", size = 128, sha256 = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef" }
```

The bounded YAML maps documented weapon-set names to indexed object IDs.
Existing IDs may be replaced and new indexes may append sequentially. Pointer
aliases and every omitted set are preserved when later sets are relocated. See
[KH2 weapon entities](formats/kh2-went-table.md).

```toml
[[variants.operations.recipe.entries]]
selector = { by = "named", kind = 2, name = "memt" }
action = { kind = "list_patch", table = "kh2_member", source = "content/member.yml", size = 128, sha256 = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef" }
```

The bounded YAML applies complete member records by index and complete edits
to one of the seven fixed party-index records. New member indexes extend the
table deterministically while retaining the original party trailer. See
[KH2 member table](formats/kh2-member-table.md).

A KH2 area-info patch is restricted to the exact top-level `arif` list entry
of `03system.bin`:

```toml
[[variants.operations.recipe.entries]]
selector = { by = "named", kind = 2, name = "arif" }
action = { kind = "list_patch", table = "kh2_area_info", source = "content/arif.yml", size = 128, sha256 = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef" }
```

The bounded YAML maps documented world names to zero-based area indexes and
partially edits their 64-byte records. Existing omitted fields remain intact;
new indexes extend only that world with zero records and relocate all later
world pointers deterministically. See
[KH2 area info](formats/kh2-area-info-table.md).

A KH2 localized place patch is restricted to a type-2 world entry of a
documented `msg/{language}/place.bin` BAR:

```toml
[[variants.operations]]
kind = "transform"
target = { path = "msg/us/place.bin" }

[variants.operations.recipe]
format = "bar_v1"

[[variants.operations.recipe.entries]]
selector = { by = "named", kind = 2, name = "al" }
action = { kind = "list_patch", table = "kh2_place", source = "content/place.yml", size = 48, sha256 = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef" }
```

The bounded YAML replaces complete four-byte place records by index and may
extend only the selected world with zero records. See
[KH2 place tables](formats/kh2-place-table.md).

A root KH2 object-entry patch is represented directly as an operation:

```toml
[[variants.operations]]
kind = "list_patch"
target = { path = "00objentry.bin" }
table = "kh2_object_entry"
source = "content/objects.yml"
size = 128
sha256 = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef"
```

The verified YAML maps an object ID to a bounded partial record edit. Multiple
root patches compose from low to high profile priority. Existing records keep
their original order and every undeclared byte; validated new IDs are appended
in numeric order. See [KH2 object entries](formats/kh2-object-entry.md).

A KH2 local-set patch is a typed action at position 4 of the
`07localset.bin` BAR:

```toml
[[variants.operations.recipe.entries]]
selector = { by = "position", position = 4 }
action = { kind = "list_patch", table = "kh2_local_set", source = "content/localset.yml", size = 48, sha256 = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef" }
```

The YAML is a bounded sequence of complete `ProgramId` and `MapNumber`
records. Existing IDs are updated in place and new IDs are appended
deterministically. Other targets and selectors fail closed. See
[KH2 local-set table](formats/kh2-local-set.md).

A KH2 item patch is restricted to the exact `item` list entry of
`03system.bin`:

```toml
[[variants.operations.recipe.entries]]
selector = { by = "named", kind = 2, name = "item" }
action = { kind = "list_patch", table = "kh2_item", source = "content/items.yml", size = 96, sha256 = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef" }
```

The bounded YAML contains `Items` and/or `Stats`. Existing records preserve
their undeclared bytes; validated new item records use explicit insertion
anchors or source order. See [KH2 item table](formats/kh2-item-table.md).

A KH2 libretto patch is restricted to a world-specific target and matching
two-byte BAR entry name:

```toml
[[variants.operations.recipe.entries]]
selector = { by = "named", kind = 2, name = "hb" }
action = { kind = "list_patch", table = "kh2_libretto", source = "content/libretto.yml", size = 96, sha256 = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef" }
```

The bounded YAML replaces complete content lists for declared talk-message IDs
and appends validated new IDs in source order. See
[KH2 libretto table](formats/kh2-libretto.md).

A root KH2 pause-menu selection patch targets `14mission.bin` directly:

```toml
[[variants.operations]]
kind = "list_patch"
target = { path = "14mission.bin" }
table = "kh2_selection"
source = "content/selections.yml"
size = 256
sha256 = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef"
```

Each YAML item is a complete record identified by `Id`. Matching IDs retain
their table position and are replaced; new IDs append in source order. The
reader requires `ChoiceNum` to match zero to four declared choices, validates
`ChoiceDefault`, and requires exactly 25 explicit padding bytes before it
returns output. See [KH2 selection table](formats/kh2-selection-table.md).

A root KH2 jigsaw patch targets `15jigsaw.bin` directly:

```toml
[[variants.operations]]
kind = "list_patch"
target = { path = "15jigsaw.bin" }
table = "kh2_jigsaw"
source = "content/jigsaw.yml"
size = 96
sha256 = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef"
```

Each YAML item is a complete puzzle-piece record identified by `(Picture,
Part)`. Matching identities retain their table position and are replaced; new
identities append in source order. Picture and world names are mapped through
closed documented sets before output is returned. See
[KH2 jigsaw table](formats/kh2-jigsaw-table.md).

The independently implemented KH2 system-message action keeps the selected
language explicit in the portable package:

```toml
[[variants.operations.recipe.entries]]
selector = { by = "named", kind = 2, name = "sys" }
action = { kind = "message_patch", format = "kh2_system", language = "en", source = "content/messages.yml", size = 32, sha256 = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef" }
```

Supported language selectors are `en`, `fr`, `gr`, `it`, `sp`, and `jp`.
International and Japanese system text, the current command subset, limits,
and binary validation are specified in
[KH2 message lists](formats/kh2-message-list.md).

A KH2 spawnpoint declaration is kept as verified YAML and compiled only while
preparing the selected installation:

```toml
[[variants.operations.recipe.entries]]
selector = { by = "named", kind = 12, name = "b_40" }
action = { kind = "spawn_point", source = "content/spawn.yml", size = 128, sha256 = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef" }
```

Its independently specified binary layout, accepted YAML fields, safety limits
and current signal-record restriction are documented in
[KH2 spawnpoints](formats/kh2-spawnpoint.md).

A KH2 area-script action carries one or more ordered, verified declarative
sources:

```toml
[[variants.operations.recipe.entries]]
selector = { by = "named", kind = 13, name = "evt" }
action = { kind = "area_data_script", sources = [
  { source = "content/base.asm", size = 24, sha256 = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef" },
  { source = "content/override.asm", size = 24, sha256 = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef" }
] }
```

Programs not declared by any source retain their original bytes. Later sources
have precedence for repeated program IDs. The strict command subset, binary
validation, limits, and cancellation behavior are documented in
[KH2 area scripts](formats/kh2-area-script.md).

A KH2 synthesis action carries one or more ordered, verified YAML sources:

```toml
[[variants.operations.recipe.entries]]
selector = { by = "named", kind = 45, name = "reci" }
action = { kind = "synthesis_patch", format = "recipe", sources = [
  { source = "content/base.yml", size = 24, sha256 = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef" },
  { source = "content/override.yml", size = 24, sha256 = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef" }
] }
```

Formats `recipe`, `condition`, and `level` are bound respectively to the exact
`reci`, `cond`, and `leve` Synthesis entries in `mixdata.bar`. Sources apply in
declared order. Matching identities are replaced and new identities append in
source order. These formats replace complete records; omitted fields take their
documented default. See
[KH2 synthesis tables](formats/kh2-synthesis-tables.md).

Describing a recipe does not imply every adapter can execute it. Adapter
validation occurs before staging and must reject the entire plan when an archive
format, selector, nesting level, or target is not implemented.

### Entries with several patches

Since version 5, a `list_patch` or `message_patch` entry can have more patches in `then`. They
are applied in order after the first one:

```toml
[[variants.operations.recipe.entries]]
selector = { by = "named", kind = 2, name = "sys" }

[variants.operations.recipe.entries.action]
kind = "message_patch"
format = "kh2_system"
language = "en"
source = "content/names.yml"
size = 14
sha256 = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef"
then = [
  { source = "content/more-names.yml", size = 18, sha256 = "abcdef0123456789abcdef0123456789abcdef0123456789abcdef0123456789" },
]
```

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
| Archive file size | 17 GiB |
| Archive entries | 50,000 |
| Manifest size | 64 MiB |
| One uncompressed entry | 16 GiB |
| Total uncompressed data | 17 GiB |
| Compression ratio | 1,032:1 (the most Deflate can reach) |

Limits are defense-in-depth against resource exhaustion and ZIP bombs. The
manifest allowance accounts for normalized packages with thousands of explicit
operations: each operation carries a target, size and digest even when the
source manifest was much smaller. They may become configurable later, but
relaxing them must remain an explicit user or policy decision.

Only stored and Deflate-compressed ZIP entries are accepted in all current
versions.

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
by an older importer. The name of a package made from a repository has the revision of the
importer, so an older package is not used again.

The desktop extracts the importer's strict, trailing v1 attribution from the
description into a separate HTTPS repository link. Invalid/unrecognized text
remains plain text; arbitrary description links are not automatically opened.
The game badge is derived from variant game IDs, not names or descriptions.
Technical details load declared targets in pages of at most 100 with a bounded
scroll area (including plain, partitioned or opaque targets and action labels).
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
