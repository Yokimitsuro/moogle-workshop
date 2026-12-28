# Experimental PC adapter

Implemented in `moogle-adapter-pc` for the games that keep their files in HED/PKG
packages: KH1, Re:Chain of Memories, KH2, Birth by Sleep and Dream Drop Distance.
`games.rs` has the executable, the collection and the packages of each one. It uses
independent
[HED/PKG parsing and rebuilding](formats/pc-hed-pkg.md).

## What works in the core

- Validate the collection marker and the concrete KH1 AMD64 executable.
- Read the five `Image/<language>/kh1_*.hed` indexes without extraction.
- Replace an existing complete base asset without decrypting its original.
- Decode base assets stored as plaintext, encoded bytes, or encoded zlib, then
  rebuild one level of an existing BAR from direct, digest-verified copy leaves.
- Decode an existing remastered BAR section in the same three storage modes,
  rebuild it in staging and replace only that section.
- Map `remastered/<base path>/<section name>` into the correct package.
- Resolve the complete plan before writing even temporary output. Missing,
  ambiguous, empty or unsupported targets block the entire plan.
- Stage only affected HED/PKG pairs with bounded streaming copies, SHA-256
  verification, disk-space checks and cancellation. Unaffected encoded assets
  remain byte-for-byte copies; rebuilt assets use the observed plaintext storage
  form. No external tools are required at runtime.
- Connect prepared output to `FileInstaller`: snapshot validation, backups,
  installation, cancellation and journal recovery work on synthetic fixtures.
- Preserve priority: the final/highest-precedence replacement in a PatchPlan wins.
- Patch the fixed resource-name table of an existing canonical KH1 ARD from
  ordered, bounded YAML mappings. Sources compose from low to high precedence;
  undeclared slots and every byte outside the table remain unchanged.
- Restrict the KH2 `przt` list patch to the exact type-2 entry in
  `00battle.bin`; existing IDs preserve undeclared bytes and complete new IDs
  append deterministically.
- Restrict the KH2 `btlv` list patch to the exact type-2 entry in
  `00battle.bin`; existing IDs preserve undeclared world levels and padding,
  while complete new IDs append deterministically.

`PcAdapter::open(game, root, language, stable_installation_id, observer)` supplies the
adapter of any of these games. `prepare(plan, ContentProvider, staging_parent, observer)`
returns an owning `PreparedBuild`; dropping it removes only its newly created
temporary staging. `PreparedBuild::install` binds that exact plan/output to
the filesystem engine and revalidates the engine-owned snapshot before commit.
The existing `FileInstaller` handles rollback and recovery using the same stable
installation ID. No installer logic lives in the UI.

The application must validate profile game, edition, store and build constraints
before preparing a plan, persist the installation ID, and keep the game/store
updater stopped throughout install and recovery. The low-level API does not stop
processes, infer a store, or invent a supported retail build from a valid PE file.
Observed fingerprints include the executable hash, language directory, HED
hashes and package lengths; affected packages are additionally hashed in full
before/after staging and by the transaction engine before replacement.

## CLI inspection and dry run

From the repository root, this built native CLI performs read-only inspection:

```powershell
.\target\debug\moogle-workshop.exe inspect-kh1 --root 'Z:\Program Files (x86)\Steam\steamapps\common\KINGDOM HEARTS -HD 1.5+2.5 ReMIX-' --language dt
```

Add `--asset al01.ard` to decode the bounded base into an I/O sink, print only
its decoded size, storage mode and SHA-256, and list its remastered descriptors.
No decoded bytes are retained. `dt` was observed in the owned Steam build; it is
not inferred from the UI language.
Other package-directory names are accepted explicitly but are not verified
Steam/Epic layout claims.

`check-kh1-mod <file.khmod> --root <game-root> --language dt --variant <id>
--staging-parent <existing-directory>` builds and validates the selected mod,
then deletes its temporary output. Asset operations use the same native/overlay
routing as desktop Play. Data overlays are fully materialized in temporary
storage, Lua sources are syntax-checked, and managed DLLs are PE-validated.
The command never downloads or executes a runtime, installs files, or launches
the game. Staging must be in a separate directory outside the game, preferably
on the same volume. This can copy gigabytes: only run it when a full staged dry
run is wanted.
It refuses unresolved dependencies, unsupported store/build restrictions and
wrong-game variants rather than guessing compatibility.

`audit-profile --library <absolute-library.json> --profile <profile-uuid>
--root <game-root> --language dt` verifies the saved profile and reports how
many operations route to managed overlays, scripts, plugins, or native container
rebuilds. It uses the same profile planner and PC adapter routing as Play, but it
does not stage output, change the library, restore a snapshot, install files, or
launch the game. This command is intended to catch an unexpected HED/PKG fallback
before a real profile transition. It also reports an active legacy container
snapshot because that snapshot deliberately forces one native transition before
structured overlays can be derived from validated originals. When the profile
needs Lua, native plugins, or data overlays, the audit also verifies every
committed manager-owned runtime file and performs the same read-only loader
inspection as Play. It reports whether an existing Panacea runtime is reusable,
whether a managed runtime installation is required, which files need backup, and
whether the profile cache is needed. Conflicting or modified runtime files fail
the audit without changing the installation.

`check-profile --library <absolute-library.json> --profile <profile-uuid>
--root <game-root> --language dt --staging-parent <existing-directory>` performs
the heavier end-to-end profile dry run. It resolves the complete dependency
graph and profile priority order, reopens every package, materializes all data
overlays and native recipes, validates Lua and native runtime payloads, and then
deletes its isolated staging output. It also performs the read-only runtime
inspection above. The staging parent must be outside the game, preferably on the
same volume. It never downloads or executes a runtime, installs files, changes
the library, or launches the game.

## Evidence and remaining work

Synthetic tests cover changed-size and empty payloads, unmodified data retention,
corrupt tables, limits, priority, cancellation, staging cleanup, tampering,
installation/rollback and interrupted replacement between PKG and HED. Archive
recipe tests additionally cover preserved entries, rebuilt payload verification,
opaque-base and invalid-selector rejection, cancellation at every observed
preparation boundary, and exact rollback.
The existing transaction suite also covers actual helper-process termination.
Validation on 2026-08-31: all 35 focused tests passed (8 format, 8 adapter,
19 transaction); CLI compilation, strict Clippy, formatting and diff checks passed.
No frontend or desktop rebuild was needed because this change has no UI edits.

Read-only CLI validation on 2026-08-31 successfully opened the five owned Steam
build-15194255 `dt` pairs (3,759 index records) and the 193 remastered descriptors
of `al01.ard`. No copyrighted payloads or keys were saved to the repository.
No installed game file was modified and no game launch was attempted.

Read-only profile routing validation on 2026-09-29 audited four stored profiles
against an owned Steam installation. The three non-empty profiles contained
3,079, 165, and 1,294 planned operations respectively. Every operation routed
to managed overlays, Lua, or managed runtime files; none required a native
HED/PKG rebuild and no legacy container snapshot was present. Mod identities,
payloads, keys, and installation files were not saved or changed.

Isolated materialization on the same date validated the three non-empty stored
profiles against the owned installation: one produced 3,078 overlays plus one
Lua script, another produced 165 overlays, and the third produced 1,286 overlays
plus eight managed runtime files. All temporary output was removed; no game or
library file was installed, changed, or launched. Mod identities and payloads
were not recorded in the repository.

The desktop now prepares profiles automatically from Play, with persisted
transaction ownership, recovery UI and Windows game/client checks; see
[desktop installation](desktop-installation.md). A controlled real
install/launch/restore cycle remains required before claiming build support.
Restore previous changes before applying another profile; no incremental switching.

New/deleted assets, unverified structured edits, and arbitrary native mods
remain unsupported. Direct KH1 Lua operations now use optional
[LuaBackend Hook](lua-backend-integration.md) with separate consent and the same
transaction as containers. The native hook executes only after the game starts;
the adapter never evaluates scripts. Unsupported operations still block the whole
profile. Its synthetic tests pass; it is not validated in retail gameplay.
Existing DBGHELP/configuration files can be replaced after explicit backup consent.
Their original hashes are bound to the review and their bytes remain recoverable
across profile switches. Other loader types still block this workflow.

Windows has synthetic install/restore evidence. Linux/Steam Deck, Epic and other
builds still require their own validation. Basic permissions are preserved by
the installer; exact ACL/timestamp/ADS and Windows power-loss guarantees are not
claimed. Retained transaction backups follow the engine's documented policy.

## Experimental Re:Chain of Memories direct replacements

The game is `kh-re-chain-of-memories`. The adapter validates
the individual `KINGDOM HEARTS Re_Chain of Memories.exe` executable and the
single explicit-language `Image/<language>/Recom.hed/.pkg` pair. Existing
complete base assets and remastered sections use the common bounded HED/PKG
reconstructor, external staging and journaled transaction engine. Direct Lua
and DLL targets use the same explicit native-runtime consent and game-isolated
configuration as the other enabled PC titles.

The CLI offers read-only inspection:

```powershell
.\target\debug\moogle-workshop.exe inspect-recom --root '<1.5+2.5 installation>' --language dt
```

On 2026-09-13 this command read an owned Steam `dt` index containing 12,689
bundles and a 3,952,770,624-byte package. It did not extract or modify the
package. Synthetic tests cover staging, installation, Play reconciliation,
Lua consent and exact rollback. Game-specific structured recipes that have not
been independently implemented remain blocked before any write. This is
experimental evidence, not retail gameplay validation.

## Experimental KH2 direct replacements

The same independently implemented PC HED/PKG engine covers
`kh2-final-mix`. It validates the individual
`KINGDOM HEARTS II FINAL MIX.exe` executable and requires the six explicit
`Image/<language>/kh2_{first..sixth}.hed/.pkg` pairs. It accepts complete existing
base-asset and `remastered/<base path>/<section name>` replacements, resolves the whole
profile before restoration, stages outside the game, and commits through the
same journaled transaction engine. An approved LuaBackend profile enables only
the selected game's owned script directory.

The CLI offers the corresponding read-only command:

```powershell
.\target\debug\moogle-workshop.exe inspect-kh2 --root '<1.5+2.5 installation>' --language dt
```

On 2026-09-08 this command read the six owned Steam `dt` indexes: 1,116
records in `kh2_first`; 8,995 each in `kh2_second` through `kh2_fifth`;
and 8,980 in `kh2_sixth`. It read index metadata and package lengths only.
No package was rebuilt, no installed file was changed, and no game was launched.

Synthetic tests cover six-pair detection, base and remastered replacement,
single-pair staging, transactional installation, cancellation, exact rollback,
and rejection of the KH1 Lua
runtime. Desktop Play now dispatches KH2 profiles to this adapter and restores
the previous collection snapshot before switching. This is experimental
evidence, not a supported retail-build claim.

Top-level `00objentry.bin` patches and single-level BAR recipes targeting either
a base asset or an existing remastered section, with direct
copy leaves, treasure-list patches, position-4 local-set patches, item-table
patches for the exact `item` entry of `03system.bin`, world-specific libretto
patches with matching target and entry names, and international
system-message patches use the same staged reconstructor as KH1. KH2
`00battle.bin` recipes additionally support the exact form-level,
enemy-level-parameter, character-level-up, event-bonus, prize, battle-level,
magic, limit, and voice entries.
The containing target may use any of the three independently verified storage
modes. Root object patches are applied to decoded content during staging and
committed through the same recoverable HED/PKG transaction. Nested recipes,
other structured methods,
new/deleted assets, privileged runtimes and randomizer integration remain
blocked. They require independently documented operation contracts and
synthetic format fixtures before connection.

## Experimental BBS ARC replacements

The game is
`kh-birth-by-sleep-final-mix`. The adapter validates the collection and individual game
executables, then requires the four explicit
`Image/<language>/bbs_{first..fourth}.hed/.pkg` pairs. The adapter accepts bounded
root and nested `bbs_arc` recipes selected by exact entry name. Rebuilt containers
remain in external staging until their digests and package output validate, then
use the same journaled installation and rollback engine as KH1 and KH2.

Synthetic fixtures cover four-pair discovery, ARC replacement and append,
untouched-entry preservation, transactional installation, installed-output
verification and byte-exact rollback. Desktop Play dispatches BBS profiles to
this adapter. Approved BBS Lua scripts and ARC changes share one recoverable
transaction, while every other game section in the generated runtime
configuration remains empty. No retail game launch or rollback has been claimed. See
[BBS ARC containers](formats/bbs-arc.md).

## Experimental Dream Drop Distance direct replacements

The game is `kh-dream-drop-distance-hd`. The adapter validates
the concrete `KINGDOM HEARTS Dream Drop Distance.exe` executable against the
2.8 collection root and requires the four explicit-language
`Image/<language>/kh3d_{first..fourth}.hed/.pkg` pairs. Existing complete base
assets and remastered sections use the common bounded HED/PKG reconstructor,
external staging and journaled transaction engine. Desktop Play applies a
selected DDD profile before launch and restores its owned snapshot when playing
without that profile. Direct Lua and DLL targets use the same explicit runtime
consent and game-isolated configuration as the other enabled PC titles.

The CLI offers read-only inspection and package dry-run validation:

```powershell
.\target\debug\moogle-workshop.exe inspect-ddd --root '<2.8 installation>' --language dt
```

On 2026-09-13 this command read the four owned Steam `dt` indexes. They contained
4,080, 4,341, 4,344 and 8,679 indexed bundles and package lengths of
2,982,000,752, 1,039,329,344, 5,938,127,936 and 2,386,041,040 bytes. It did not
extract, rewrite or launch anything. Synthetic tests cover four-pair detection,
single-pair staging, transaction commit, automatic Play restoration, Lua consent
and byte-exact rollback. Game-specific structured recipes without an independent
DDD format contract remain blocked. This is experimental evidence, not retail
gameplay validation.
