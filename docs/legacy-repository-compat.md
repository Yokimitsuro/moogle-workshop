# Legacy repository compatibility

Status: independent compatibility subset, recipe revision 55.

Moogle Workshop does not use, link, execute, or build another mod manager. This translator
reads the public declarative `mod.yml` contract from an HTTPS Git repository, a
ZIP archive chosen by the player, or one of the five KHPCPatchManager archive
extensions and maps supported data into the native `.khmod` format.

## Local legacy ZIP archives

The file picker accepts `.zip` and the five `*pcpatch` extensions, and also `.khmod`, `.pak`,
`.days` and `.recoded` files, which have [their own rules](external-mod-sources.md). A legacy archive is reviewed before
consent and conversion, using the same game selection, dependency,
script inventory, artwork, and recipe review shown for a Git repository. It is never extracted
beside the selected file or into a game installation.

Extraction happens in a per-operation application-owned temporary directory. The importer
accepts exactly one `mod.yml`, either at the archive root or inside one top-level wrapper folder.
Every other entry must share that root. The mods of the [PC ports and Melody of
Memory](ports-adapter.md) are the only ones that do not need a `mod.yml`. Absolute paths, parent traversal, backslashes, encrypted
entries, links, special files, unsupported compression, duplicate paths, Windows case collisions,
oversized entries, excessive aggregate size, and suspicious compression ratios are rejected
before conversion. Only Stored and Deflate entries are supported. Cancellation or any error
removes the temporary checkout and publishes nothing.

A [seed of Archipelago](archipelago.md) has an `archipelago.json` next to its `mod.yml`. It
says the game and the player, and the importer adds the mods that the seed needs, in their order. The
ZIP of a whole game has the one of each player inside; it is opened when only one is for a known game,
and its identity is the one of the seed. The table of games and mods is in
`crates/repository-import/src/seed.rs`.

The archive SHA-256 is its stable local source revision. Required repository dependencies remain
HTTPS-only and are independently downloaded, reviewed, translated, and verified as a complete
graph before the root package is published.

Supported fields:

- `title`, `originalAuthor`, `description`, and `game`. Without a title, the name of the
  repository is used;
- `download`, the name of a file of the last release or a list of them, each one also as
  `{file: name, option: part, group: name}`. See [files of a release](external-mod-sources.md#files-of-a-release);
- an empty or null `dependencies` value, or a bounded list of required
  `{name: owner/repository}` GitHub dependencies. Each dependency is mapped to
  the same game-scoped package identity with an unrestricted version range.
  Exact dependency repository URLs are shown during review. The player is asked about
  the ones that are not in the library, and a no adds nothing. Confirmation
  downloads, translates and verifies the complete required graph before any
  package is published. Dependencies are assigned before the requested mod
  when it is added to a profile;
- `assets` entries with `name`, `method: copy`, and a leaf `source.name`. If a copy names
  several files, the first one is used and the review says so. On systems that tell capital
  letters apart, a file is also found when only its capital letters are different;
- `preferences` and the `condition` of an asset. Each value of a preference becomes an option
  of the package, such as `Royal Gold` in the group `Crown`, or only `Crown` when the preference is just on or
  off. The changes of the initial value are always applied, and the options replace them. The
  values of one preference exclude each other. The review asks which ones start on;
- several changes to the same file. They are joined in the order of the recipe: a later whole
  file replaces what came before, patches of the same table or texts are applied one after
  another, and a change of an archive that the mod also copies is made to the copy of the mod;
- in Kingdom Hearts III and 0.2, only `copy` of `.pak` files. They are added next to the ones of
  the game;
- PC import accepts an absent or empty `platform`, `platform: both`, and
  `platform: pc`. Assets marked `platform: ps2` are ignored consistently during
  review, script inspection, target listing, and package translation. Unknown
  platform values fail review, and a manifest with no PC assets is not imported;
  existing complete PC base assets and remastered sections are routed to the
  game adapter without changing the repository data;
- `method: binarc` or its `method: bar` alias containing bounded positional `index` selectors or exact
  symbolic `(type, name)` selectors and `copy` leaves. These become native
  version-2 archive recipes rather than flattened whole-file replacements.
  The established manifest schema initializes an omitted archive-entry `index`
  to zero, so an entry with neither `name` nor an explicit `index` is translated
  deterministically as position zero. Named entries and explicit positions keep
  their existing precedence and duplicate checks.
  Every named value in the published BAR type table has a verified numeric
  selector mapping; the unassigned values 26, 27, and 35 are not guessed. See
  [KH2 BAR](formats/kh2-bar.md) for the complete list. These identities permit
  exact opaque copy replacement and route structured recipes such as
  `type: Imgz`; they do not imply a parser for every payload type. A direct-copy
  source leaf without `type` reads immutable repository content.
  `type: internal` instead names a logical resource in the user's verified
  original installation and becomes a content-free version-4 package action.
  The PC adapter resolves the source to exactly one HED/PKG entry or remastered
  section and checks its decoded size before creating staging. Opaque keys,
  physical paths, runtime files, absent sources, and ambiguous sources fail
  without modifying the installation. Original-resource copies are supported
  both as root operations and as leaves in native BAR and BBS ARC recipes.
  Other source `type` values remain inert legacy metadata and continue to select
  immutable repository content;
- top-level `specifications` values 0 and 1 are accepted explicitly. A newer
  value fails during review instead of being treated as a compatible recipe;
- `motionsetType` values `Default`, `Player`, and `Raw` (or 0, 1, and 2)
  are accepted only on BAR/binarc recipes. Existing motion-set BAR headers are
  validated and preserved during every staged rebuild; unknown values fail
  before the installation transaction begins. A missing named nested BAR may be
  initialized in staging only when its complete recipe tree is independently
  constructible from immutable copy leaves, compiled spawnpoints, or further
  constructible named BARs. Indexed selectors and structured patches still
  require an existing base;
- `method: listpatch` for the KH2 `trsr` table, nested under an exact
  `type: List`, `name: trsr` archive selector and containing exactly one plain
  YAML source. It becomes a typed native treasure-table patch rather than an
  opaque file replacement;
- `method: listpatch` for the KH2 `cmd` table inside `03system.bin`.
  Existing 48-byte command records retain their order and undeclared fields;
  validated new IDs are appended in source order;
- `method: listpatch` for the KH2 `sklt` table inside `03system.bin`.
  Existing skeleton records preserve undeclared bone values. New character IDs
  require both bone values and are appended in source order;
- nested `method: listpatch` with one plain `type: fmlv` YAML source for the
  exact `fmlv` list entry of `00battle.bin`. Existing form-level records
  preserve undeclared fields and packed nibbles; complete new records append
  in deterministic order after identity and form-group validation;
- nested `method: listpatch` with one plain `type: lvpm` YAML source for the
  exact `lvpm` list entry of `00battle.bin`. It partially edits one of the 99
  fixed enemy level-parameter records and cannot resize the table;
- nested `method: listpatch` with one plain `type: lvup` YAML source for the
  exact `lvup` list entry of `00battle.bin`. It partially edits the fixed
  levels 2 through 100 of thirteen character blocks after validating the null
  sentinel, pointer layout, character identity, and level identity;
- nested `method: listpatch` with one plain `type: bons` YAML source for the
  exact `bons` list entry of `00battle.bin`. Existing event/character rewards
  preserve undeclared fields; complete new identities append in deterministic
  order after character and identity validation;
- nested `method: listpatch` with one plain `type: przt` YAML source for the
  exact `przt` list entry of `00battle.bin`. Existing prize/drop records retain
  undeclared fields and padding; complete new IDs append in numeric order;
- nested `method: listpatch` with one plain `type: btlv` YAML source for the
  exact `btlv` list entry of `00battle.bin`. Existing world battle-level records
  retain undeclared levels and padding; complete new IDs append in numeric order;
- nested `method: listpatch` with one plain `type: magc` YAML source for the
  exact `magc` list entry of `00battle.bin`. Existing magic records are selected
  by `Id`, `Level`, and `World`, preserve undeclared fields and padding, and
  complete new keys append in deterministic order;
- nested `method: listpatch` with one plain `type: limt` YAML source for the
  exact `limt` list entry of `00battle.bin`. Existing limit records are selected
  by their complete character, summon, group, world, and ID identity; complete
  new keys append in deterministic order;
- nested `method: listpatch` with one plain `type: vtbl` YAML source for the
  exact `vtbl` list entry of `00battle.bin`. Existing voice records are selected
  by `CharacterId` and `Id`, preserve omitted fields, and complete new keys
  append in deterministic order with exactly five voice pairs;
- nested `method: listpatch` with one plain `type: enmp` YAML source for the
  exact `enmp` list entry of `00battle.bin`. Existing enemy-parameter records
  are selected by ID and preserve omitted fields and health slots; complete new
  IDs append in deterministic order;
- nested `method: listpatch` with one plain `type: sstm` YAML source for the
  exact type-2 `sstm` entry inside the type-1 `pref` entry of `03system.bin`.
  The one fixed system-parameter record supports bounded partial edits while
  preserving its pointer header and every omitted field;
- nested `method: listpatch` with one plain `type: fmab` YAML source for the
  exact type-2 `fmab` entry inside the type-1 `pref` entry of `03system.bin`.
  Sequential or explicitly indexed movement-ability records replace complete
  fixed-size records after canonical pointer and finite-value validation;
- nested `method: listpatch` with one plain `type: prty` YAML source for the
  exact type-2 `prty` entry inside the type-1 `pref` entry of `03system.bin`.
  Named character edits preserve the fixed pointer table, shared record aliases,
  omitted fields, and every unselected byte;
- nested `method: listpatch` with one plain `type: plrp` YAML source for the
  exact type-2 `plrp` entry of `00battle.bin`. Records are selected by
  `(Character, Id)` and preserve omitted fields and reserved bytes;
- nested `method: listpatch` with one plain `type: atkp` YAML source for the
  exact `atkp` list entry of `00battle.bin`. Existing attack-parameter records
  are selected by `Id` and `SubId`, and by `Switch` when the game repeats them, and
  preserve omitted bytes; complete new
  identities append in deterministic order;
- nested `method: listpatch` with one plain `type: soundinfo` YAML source for a
  documented world entry of `12soundinfo.bar`. Existing records are selected
  by `Index` and preserve omitted words; complete new records append
  sequentially without gaps;
- nested `method: listpatch` with one plain `type: went` YAML source for the
  exact top-level `went` entry of `03system.bin`. Documented weapon sets accept
  indexed object-ID replacements and sequential additions while preserving
  pointer aliases and omitted sets;
- nested `method: listpatch` with one plain `type: memt` YAML source for the
  exact top-level `memt` entry of `03system.bin`. Complete member records may
  replace or append by index, named story-flag worlds are encoded explicitly,
  and the fixed seven-record party-index trailer remains bounded;
- nested `method: listpatch` with one plain `type: arif` YAML source for the
  exact top-level `arif` entry of `03system.bin`. Documented world names select
  bounded area records, omitted fields remain unchanged, and later world
  pointers are rebuilt when a world gains sequential zero records;
- nested `method: listpatch` with one plain `type: place` YAML source for a
  documented type-2 world entry of `msg/{language}/place.bin`. Complete
  four-byte records replace by index; higher indexes grow only that world
  table with bounded zero records;
- top-level `method: listpatch` for `00objentry.bin` with one plain
  `type: objentry` YAML source. It becomes a typed root-table operation.
  Existing records retain their original order and undeclared bytes; new IDs
  are appended in numeric order after strict validation;
- nested `method: listpatch` with one plain `type: localset` YAML source for
  position 4 of `07localset.bin`. Existing records retain their order and new
  program IDs are appended in numeric order after strict validation;
- nested `method: listpatch` with one plain `type: item` YAML source for the
  exact `item` list entry of `03system.bin`. Item and statistic edits preserve
  undeclared bytes; validated new records use explicit anchors or source order;
- nested `method: listpatch` with one plain `type: shop` YAML source for the
  exact `shop` list entry of `03system.bin`. Shops are selected by ID, indexed
  inventory and product records may replace or append sequentially, and every
  referenced item must exist in the valid-product table;
- nested `method: listpatch` with one plain `type: libretto` YAML source for a
  world-specific `libretto-xx.bar`. The exact two-byte BAR entry name must match
  the target suffix; message routing edits preserve unmodified blocks and append
  validated new IDs in source order;
- top-level `method: listpatch` for `14mission.bin` with one plain
  `type: slct` YAML source. Complete 64-byte pause-menu selection records replace
  matching IDs or append in source order after choice, padding, count and table
  validation;
- top-level `method: listpatch` for `15jigsaw.bin` with one plain
  `type: jigsaw` YAML source. Complete ten-byte puzzle-piece records replace by
  `(Picture, Part)` identity or append in source order after bounded enum, count,
  identity and layout validation;
- `method: kh2msg` for a `type: List` BAR entry and one or more plain YAML
  sources, all with the same explicit `language`. The translator preserves it as a typed
  message patch; international and Japanese system text are encoded
  independently and bounded. Unknown glyphs and unverified commands fail closed;
- `method: spawnpoint` for an exact `type: AreaDataSpawn` BAR entry and
  exactly one plain YAML source. The source is compiled into the independently
  specified version-two spawn layout with bounded groups, entities, event
  activators, walk paths, return parameters, and signal records;
- `method: areadatascript` for an exact `type: AreaDataScript` BAR entry
  and one or more plain declarative sources. Sources are preserved in declared
  order and compiled by the independent bounded implementation. Declared
  program IDs replace matching programs while undeclared original programs are
  preserved byte-for-byte. All publicly documented commands and AreaSettings
  commands are supported. `SetJump` accepts its named pairs in any order and
  applies zero defaults to omitted pairs. Unknown commands and malformed options
  block the complete profile;
- `method: bdscript` for an exact `type: Bdx` BAR entry, or for a direct BDX
  target, with exactly one plain source. The independent bounded assembler
  supports the documented header, triggers, text and BSS sections, labels,
  constants, data and reserve directives, instruction aliases, and relative
  includes. Includes stay inside the reviewed repository, reject symlinks and
  traversal, and are limited by depth, file count, aggregate input, statement,
  and output budgets. The compiled BDX is stored as an immutable verified
  package payload; no external assembler or executable is invoked. See
  [KH2 scripts](formats/kh2-bdscript.md);
- `method: imd` and `method: imgd` with exactly one PNG or validated IMGD
  source, and `method: fac` with one or more such sources in declared order.
  These recipes are accepted at the root and inside supported BAR trees.
  Optional `isSwizzled` metadata is restricted to the image source. PNG input,
  indexed palettes, PS2 page swizzle, output sizes and existing IMGD structures
  are bounded and validated before an immutable package payload is created.
  Indexed `imz`/`imgz` recipes are also supported at root or inside BAR recipes.
  They preserve untouched images, accept existing index replacements and exact
  end appends, and reject duplicate or sparse indices. See
  [KH2 IMGD, IMGZ and FAC images](formats/kh2-imgd-fac.md);
- `method: bbsarc` at the root or nested inside another `bbsarc`. Entries use an
  exact printable ASCII name of 1 to 16 bytes. Copy leaves replace an existing
  entry or append a missing one; nested recipes rebuild from the inside out.
  Existing order, links and untouched payloads are preserved. Duplicate names,
  malformed archives and attempts to replace linked entries fail closed. See
  [BBS ARC containers](formats/bbs-arc.md);
- `method: synthpatch` for the exact `type: Synthesis` entries `reci`, `cond`,
  and `leve` of `mixdata.bar`. One or more plain YAML sources must declare the
  matching `recipe`, `condition`, or `level` type. Sources retain author order;
  records replace by their verified identity and new records append in source
  order. See [KH2 synthesis tables](formats/kh2-synthesis-tables.md);
- top-level `method: kh1ardresource` for a KH1 `.ard` target and one or more
  plain YAML sources. Sources retain author order and map zero-based resource
  slots to replacement names. The adapter accepts only an existing canonical
  32-entry KH1 ARD, changes only fixed 32-byte resource-name slots, and rejects
  insertion, deletion, non-ASCII names, duplicate indexes, malformed offsets,
  and out-of-range slots. See [KH1 ARD resources](formats/kh1-ard-resource.md);
- top-level `method: synthpatch` with one or more plain YAML sources of a single
  `recipe`, `condition`, or `level` type. Author order is preserved and the
  selected table is patched as an existing KH2 root asset;
- `multi: [{name: ...}]` expands into separate logical replacements with a shared
  verified payload; exact repeated target/source pairs are deduplicated;
- top-level `required: true` is preserved for the primary target and every
  `multi` destination. The selected adapter skips only a target that is absent
  from that verified installation; malformed or ambiguous existing targets
  still reject the complete plan before staging;
- a normalized `source.highdef` path is accepted on IMGD, FAC and IMGZ image
  inputs. PC imports prefer that source over the console-sized `name` fallback,
  then compile only the selected image into the verified package payload. It is
  not treated as a second replacement or silently installed alongside it;
- root `language`, `isSwizzled`, and `index` fields are accepted because they are
  part of the public recursive asset schema, but remain source-only metadata and
  do not change a root recipe;
- `package` is preserved as an explicit storage partition. The PC adapter accepts
  only the package names belonging to the selected game, searches only that
  HED/PKG pair, and rejects an unknown partition or a missing asset before staging.
  Package matching is ASCII case-insensitive. The optional shared `Theater` pair
  in the 1.5+2.5 collection is available only through this explicit field and
  never participates in ordinary unpartitioned lookup;
- backslashes in repository and logical paths are normalized to `/` before
  traversal, absolute-path and case-collision checks; `platform: pc` is accepted.

The YAML reader recognizes nested source recipes and container selectors using
`index` instead of `name`. File leaves still require a name. The accepted YAML
tree is bounded to depth 32 and 500,000 value nodes, in addition to the 16 MiB
source cap and 50,000 expanded destination cap. Native package recipes are
independently bounded to depth 16 and 65,536 entries.

Non-PC selectors, duplicate selectors, unknown asset options, unsupported
symbolic archive types, every other list table, and
every method other than the listed subset fail closed instead of being silently
dropped. Any unsupported recipe blocks the entire package, including otherwise
supported copies; no partial complex-mod import is marked successful.

There is one exception: a change whose files are not in the repository is left out, because the
author forgot them or they come from another place. The review says so. If no change is left,
the mod is not imported, and the message suggests to look for a program of the author.

The native PC adapters currently execute KH1 ARD resource-name patches, root `00objentry.bin`,
`14mission.bin`, `15jigsaw.bin`, and KH2 synthesis-table patches, plus bounded BAR recipe trees with direct copy leaves,
the typed KH2 treasure, command, skeleton, form-level, enemy level-parameter,
character level-up, event bonus, prize, battle-level, magic, limit, voice,
enemy-parameter, system-parameter, movement-ability, party-parameter, player-parameter,
attack-parameter, sound-info, and localized place table patches, the KH2
weapon-entity, member, and area-info tables,
typed KH2 system-message patches, typed KH2
spawnpoint compilation, ordered KH2 area-script patches, and the three KH2
synthesis-table patches. BDX text sources and IMGD/IMGZ/FAC image recipes are
compiled during import into verified replacement payloads and then participate
in ordinary transactional archive replacement against an existing base asset
or remastered section stored as plaintext, encoded bytes, or encoded zlib; no
assembler or image converter runs against the installation. Multiple patches for the
same object table, selection table, jigsaw table, treasure table, command table, skeleton
table, form-level table, enemy level-parameter table, character level-up table,
event bonus table, prize table, battle-level table, magic table, limit table,
voice table, enemy-parameter table, system-parameter table, movement-ability table,
party-parameter table, player-parameter table, attack-parameter table, sound-info table, weapon-entity table, member table,
area-info table, place table, synthesis table, message list,
or area-script
program compose from low to high precedence. A later edit follows the table's
documented semantics: partial tables override only declared fields, while
complete-record tables such as movement abilities replace the selected record.
The archive is rebuilt in staging and then
committed through the same journaled HED/PKG transaction as ordinary
replacements. An immutable copy leaf, compiled spawnpoint, or recursively
constructible BAR recipe with an exact named selector may append a missing
unlinked BAR entry. A missing nested BAR is initialized in staging with the
validated `motionsetType` declared by the legacy recipe. Indexed selectors and
structured patches that require an existing base still fail when absent. Nested BAR entries are rebuilt from the innermost recipe outward,
with a maximum depth of 16, a recursive 65,536-entry cap, a 64 MiB verified leaf
payload budget, and a 64 MiB cap for each materialized nested archive. Other root list tables
and native binary recipes remain blocked.
Adapter validation rejects unsupported
portions before any game write.

For KH1, Re:Chain of Memories, KH2, BBS and Dream Drop Distance, a required direct copy/add target that is absent from every
native HED/PKG index is given to the game by Panacea, from the folder of the prepared files.
If the game does not have Panacea, *Play* asks before downloading and installing it. A missing
root BAR can use the same route when its final named recipe tree is independently
constructible, or when a preceding verified replacement supplies its base.
Payloads and generated BARs are materialized and hash-verified before restoration,
then rehashed into the same recoverable transaction as settings and native package
changes. Missing conditional targets are skipped. Partitioned targets, remastered
sections, and recipes needing unavailable entries still fail before restoration.
The manager never guesses HED/PKG entries, and never repairs a Panacea that another program
installed.

The experimental BBS PC adapter opens the four `bbs_{first..fourth}` HED/PKG
pairs and executes `bbsarc` recipes through the same staging, verification,
journaling and rollback boundary. Direct BBS Lua targets use the separately
consented standalone runtime and participate in the same recoverable transaction.

The experimental Dream Drop Distance PC adapter opens the four
`kh3d_{first..fourth}` HED/PKG pairs. Existing complete base assets and
remastered sections use the common bounded staging, verification, journaling and
rollback boundary. Direct Lua targets use the same separately consented runtime;
game-specific structured recipes without an independent DDD contract remain
blocked before restoration.

Known game values include `kh1`, `kh2`, `recom`/`com`, `bbs`, `ddd`/`kh3d`,
`kh02`/`kh0.2`, `kh3`, `khdays`, `khcoded`, `khmom`, `khrecoded`, and the equivalent canonical game IDs. Metadata mapping
does not imply a supported retail-build claim; adapter status is recorded in the
compatibility matrix.

The desktop first downloads and reviews a repository and displays its declared
game. The user accepted adding it before the download, so the import follows
without another confirmation. It waits for the user only when the game must be
chosen or the mod cannot be imported. One app-owned checkout is retained until
import, replacement by another review, or app exit. Importing never reclones.
The frontend receives a checkout-bound token, not an arbitrary filesystem path.

The summary shows the game name. The declared target paths and the scripts and libraries of
the mod are in a collapsed details section.
Imports/downloads run in a killable helper with measured phase progress;
see import-operations.md for cancellation and temporary-file ownership.

Optional icon and preview rasters are preserved under media/ in the generated
package. A normalized repository-local `logo` path declared in `mod.yml` takes
precedence as the icon. Its raster type is detected from bounded content, so the
source filename does not need a conventional extension. If it is absent or invalid,
the importer falls back to a conventional icon. Independently, it discovers icon,
preview, preview-1, preview-2 and preview-3 with .png/.jpg/.jpeg/.webp at repository
root or inside media/. Root takes precedence.
At most one icon and three previews are copied after bounded raster checks;
invalid, oversized or symlinked images are ignored. Declared paths cannot escape
the checkout, no network image fetch occurs, and an explicit logo is not duplicated
as a preview. Previously generated packages require reimport. The revision in the name of the
package, `-recipe55`, prevents reimport from silently reusing a package that
predates current media, multi-destination, spawnpoint, area-script, root
object-table, selection-table, jigsaw-table, command-table, skeleton-table, form-level-table,
enemy-level-parameter-table, character-level-up-table, event-bonus-table,
prize-table, battle-level-table, magic-table, limit-table, voice-table,
enemy-parameter-table, system-parameter-table, movement-ability-table,
party-parameter-table, player-parameter-table, attack-parameter-table,
sound-info-table, weapon-entity-table, member-table, area-info-table, place-table,
local-set, item-table, shop-table, libretto-table, synthesis-table, KH1 ARD resource,
dependency,
explicit package-routing, BBS ARC, or motion-set BAR creation recipes. Mod ID,
version and profile membership are
unchanged. A newer commit takes the place of the old one, as described in
[library and profiles](library-profiles.md#new-versions-of-the-mods). Gallery previews are never substituted
for missing icons.

Declared logos and optional conventional artwork are treated as bounded
presentation media and never as patch content. Gallery previews are never used as
icons unless the manifest explicitly declares that local file as its logo.

Missing or unrecognized `game` values require explicit selection. Neither the
title nor the URL name is evidence of the game. Known declarations cannot be
overridden with a different title. Game selection is included in package identity
and cache filenames, preventing reuse of an archive for the wrong game.

Collection manifests declare `isCollection`, `collectionGames`, and optional
per-asset `game` scopes. One that declares a single known game is a normal mod of that game. Review exposes only game slices whose complete enabled
recipe can be translated. Confirmation creates one independently identified
package for the selected game, retaining global assets and excluding assets for
other games. `collectionOptional` assets are preserved as verified package
options, remain disabled by default, and can be enabled independently in each
profile. Changing an option does not regenerate or duplicate the imported
package.

Clone HTTP 401/403/404 errors explain that the public repository may be missing,
private or inaccessible. They are not reported as unsupported mod formats.

Script and binary targets are displayed as privileged requirements during review.
Importing retains these payloads as inert content, never executing them.
Repository paths become package payloads and asset names become logical adapter
targets. Importing creates and verifies a local `.khmod`; it does not write to a
game installation and it never executes Lua or native binaries.

Safety boundaries:

- public HTTPS only, port 443, no credentials, proxies, submodules, local destinations, or
  symbolic links. A repository that changed its name is followed only inside the same server;
- shallow clone with 2 GiB received-data and 100,000-object limits;
- at most 50,000 assets, 4 GiB per source, and 16 GiB total;
- Git LFS pointer files are rejected instead of being mistaken for payloads;
- dependency traversal is limited to 64 repositories and 16 levels, is
  cycle-safe, and publishes the verified graph as one cancelable library change;
- unsupported methods and malformed, duplicate, or self-referential
  dependencies fail explicitly.

Future methods require their own written semantics, synthetic fixtures, parser
limits, adapter mapping, and transaction tests before they can be enabled.
