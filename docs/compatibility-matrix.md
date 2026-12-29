# Compatibility matrix

Status values are `planned`, `researching`, `experimental`, and `supported`. Nothing is `supported` until detection, plan, application, game launch, and rollback have passed on the listed edition and build.

| Family | Game or collection | Distribution | Host | Status |
|---|---|---|---|---|
| PC HD packages | Kingdom Hearts HD 1.5+2.5 ReMIX titles | Steam | Windows / Proton | researching |
| PC HD packages | Kingdom Hearts HD 1.5+2.5 ReMIX titles | Epic Games Store | Windows / Proton | researching |
| PC HD packages | Kingdom Hearts HD 2.8 Final Chapter Prologue titles | Steam | Windows / Proton | researching |
| PC HD packages | Kingdom Hearts HD 2.8 Final Chapter Prologue titles | Epic Games Store | Windows / Proton | researching |
| Modern PC packages | Kingdom Hearts III + Re Mind | Steam | Windows / Proton | researching |
| Modern PC packages | Kingdom Hearts III + Re Mind | Epic Games Store | Windows / Proton | researching |
| PS2 | Kingdom Hearts, Kingdom Hearts II, Re:Chain of Memories | Emulator/export | Windows / Linux | planned |
| PSP | Birth by Sleep | Emulator/export | Windows / Linux | planned |
| Nintendo 3DS | Dream Drop Distance | Emulator/export | Windows / Linux | planned |
| Nintendo DS tool | 358/2 Days, Re:coded | KHMelonMix 0.9.3 | Windows x86-64 | experimental |
| PC port | 358/2 Days | Its own installer | Windows x86-64 | experimental |
| PC port | coded | Its own installer | Windows x86-64 | experimental |

Non-playable cinematic collections and discontinued online/mobile titles require separate product decisions and are not implied by the rows above.

Melody of Memory is listed, found in Epic and started without mods. Its mods
cannot be installed: the catalog links to the page of each one. When Epic
installed the folder, Play asks the Epic launcher to start the game, because it
checks the account. A folder chosen by hand starts the executable directly. No
real installation has been tested yet.

On 2026-12-29 the PC ports of 358/2 Days and coded were added with their own
[adapter](ports-adapter.md). One published mod of each game was imported, installed and
removed on copies of the folders, and every file came back as it was. Neither game has
been started with a profile yet. They are only found on Windows.

On the same day, 358/2 Days with [KHMelonMix](khmelonmix-integration.md) got mods. A
published mod was put in a copy of a European ROM, and the game started with it and
reached the title screen. A mission has not been played yet. The ROM and its saved game
stayed as they were. Re:coded can only be started.

Steam Deck is included through the Windows/Proton host rows, but is not yet a
supported claim. The required hardware and SteamOS checks are tracked in
[Steam Deck validation](steam-deck-validation.md).

## Current development evidence

On 2026-09-29, optional native integrations gained a versioned, data-only
[external-tool contract](external-tool-integrations.md). The built-in Panacea
and KHMelonMix adapters now declare identity, upstream release pages, game
scope, capabilities, and sensitive host access in one validated registry. The
contract reserves process-memory and remote-session capabilities for future
randomizer bridges without exposing a generic executable launcher or allowing
imported packages to register code. This is an architectural boundary only; it
does not advertise randomizer compatibility.

On 2026-09-09, the optional [KHMelonMix integration](khmelonmix-integration.md)
added official collection-integrated and standalone layouts, bounded official
release update discovery, transactional optional assets, individual Library
entries for user-selected ROMs, cancellation, and reverse-order rollback. The
pinned 0.9.3 adapter still validates the exact archive and executable. Future
official releases additionally require a published SHA-256 digest and strict
repository URLs before they can be installed. Synthetic tests cover ROM bounds,
process gating, asset-tree bounds, and transactional replacement/restoration.
No ROM or retail game was launched, so the integration remains experimental.

Desktop KH1, Re:Chain of Memories, KH2, BBS and Dream Drop Distance Play now offer experimental optional [LuaBackend Hook](lua-backend-integration.md)
after explicit native-runtime consent. Pinned downloading, profile-owned script
dispatch and transactional runtime/configuration recovery are implemented.
This has synthetic test evidence, not a real-game run. Existing DBGHELP/configuration
replacement now requires explicit backup consent and preserves recoverable originals.
An existing structurally valid Panacea installation can instead be reused: its
runtime DLLs remain untouched and their hashes bind consent and precommit
validation. Direct `dlls/` or `dll/` AMD64 plugins, nested modules and bounded
configuration companions are now validated without loading, staged under the
selected game's manager-owned Panacea tree, and
committed with the settings and package changes in one recoverable transaction.
Required direct copy/add targets absent from the HED/PKG indexes are now streamed
to bounded, manager-owned Panacea data overlays and committed in that same
transaction; conditional absent targets are skipped. Independently constructible
missing root BAR recipes can be fully materialized and verified through the same
overlay path. Profiles launched through Play route all direct replacements through
this tree, avoiding complete HED/PKG rebuilds and making later profile activation
and removal proportional to the mod payload instead of the collection containers.
The explicit native adapter remains independently tested. Supported archive
recipes that need an existing base are materialized from validated original data
as overlays. Supported root list patches and exact copy-original operations use
the same path, composing same-table patches in profile order without rewriting
HED/PKG containers. An active legacy snapshot that owns HED/PKG files uses the
native container path for that transition so patched data is never used as an
original.
Equivalent replacements and archive changes scoped to a known physical package partition
use the same logical overlay path. Conflicting per-partition payloads remain on the
strict native route instead of being collapsed.
When Panacea is absent, Play can request explicit approval, download
the pinned official `release2-1691` archive, verify the full archive and every
selected runtime file, and install the allowlisted loader/dependency set in the
same recoverable transaction. Scripts add the separately pinned LuaBackend DLL
under Panacea. Incomplete or conflicting loader installations fail before
restoration. Lua additionally requires LuaBackend. Recipes needing unavailable
base entries remain unsupported.
The generated configuration enables only the selected game's owned profile
directory, and the selected game is bound into the consent receipt.
See [verification results](verification-2026-09-05.md). No game/build
row is promoted to supported; networked randomizers and complex overhaul
recipes remain unsupported.

On 2026-08-31, the experimental [Lua game bridge](lua-game-bridge.md) added
supervised script execution, typed memory APIs, a bounded Windows process-memory
leaf and KH1 session orchestration. This is compile-checked infrastructure, not
enabled retail-game compatibility: validated build/frame mappings, legacy API
compatibility, Discord and Play integration for that independent worker remain pending. No game
or imported script was executed. Its automated fixture tests were run in the
2026-09-05 workspace verification; retail compatibility is still unverified.

The desktop now prepares experimental KH1 profiles from Play with cancellation,
backup journals, restart recovery and Windows process/Steam metadata checks.
The pipeline and Play integration have passing synthetic regression coverage,
including loader review, stale consent, profile switching and recovery.
Neither has been validated in a real-game play cycle;
all game/build support rows remain unchanged. See
[desktop installation](desktop-installation.md). Linux and Steam Deck use the same
steps, without evidence from real games. Unsupported profile operations block launch; no partial profiles.

On 2026-08-31 an experimental [PC adapter](pc-adapter.md) connected
bounded remastered-asset HED/PKG rebuilding to the filesystem transaction engine.
Synthetic tests exercise staged modification, installation and exact byte rollback,
including interruption between the pair replacements. The native CLI also read
the owned Steam build-15194255 `dt` indexes and `al01.ard` metadata successfully.
No real-game installation or launch was attempted. Game rows remain `researching`;
the core is experimental, and desktop Play, live Lua and other game adapters are
not enabled by this change.

On 2026-08-31 the generic [filesystem transaction engine](filesystem-transactions.md)
passed 19 tests on Windows using temporary, synthetic installations, including
abrupt process-exit recovery and rollback. This does not change any game/build
status: real-game adapter validation remains pending. Desktop integration is
now available through the separate experimental workflow described above.

The independent `moogle-formats-bar` core provides bounded directory reading and
staged, copy-on-write payload replacement. Version-2 package recipes and the
legacy repository translator can now represent recursive archive trees. Its PC
path also follows the public per-asset platform selection: absent, empty,
`both`, and `pc` assets participate in PC review and translation, while `ps2`
assets are omitted consistently. Unknown platform values and manifests without
any applicable PC assets fail before package publication. The PC adapters
execute a deliberately bounded subset: recursive decoded BAR levels
with positional or exact native selectors, direct copy leaves, every
independently documented KH2 `listpatch` table, KH2 international and Japanese
system-message patches, KH2
spawnpoint compilation, the verified KH2 area-script command subset, the three
bounded synthesis tables in `mixdata.bar`, and
top-level KH2 object-entry patches. Top-level KH1 ARD resource-name patches are
also supported for existing canonical resource tables; ordered YAML sources
compose by profile priority and change only fixed resource-name slots. Position
4 of `07localset.bin` is also
supported as a typed KH2 local-set patch, while the exact `item` and `shop`
entries of `03system.bin` support typed item/statistic and shop/inventory/product
patches.
World-specific `libretto-xx.bar` assets support typed talk-message routing
patches when the exact BAR entry name matches the target suffix.
`14mission.bin` supports typed pause-menu selection patches with complete
validated 64-byte records.
The exact `fmlv` entry of `00battle.bin` supports typed form and summon level
patches with validated packed nibbles and partial-field preservation.
The exact `lvpm` entry supports typed partial edits to its fixed 99 enemy-level
records without permitting table growth.
The exact `lvup` entry supports typed partial edits to the fixed levels 1
through 99 of thirteen validated character blocks while preserving pointers
and undeclared record fields.
The exact `bons` entry supports typed partial reward edits keyed by event and
character, including deterministic insertion of complete new identities.
The exact `przt` entry supports typed partial prize/drop edits and deterministic
insertion of complete new IDs while preserving undeclared bytes and padding.
The exact `btlv` entry supports typed partial world battle-level edits and
deterministic insertion of complete new IDs while preserving undeclared values
and padding.
Documented world entries of `12soundinfo.bar` support typed partial sound and
footstep edits plus sequential complete additions while preserving omitted
words.
The exact top-level `went` entry of `03system.bin` supports typed indexed
weapon-entity edits. Sequential additions rebuild all word-offset pointers
while preserving aliases and every omitted weapon set.
Multiple patches for the same documented list table, synthesis table, KH1 ARD
resource table, message list, or area-script program
compose from low to high precedence while preserving fields or programs not
mentioned by later patches. Synthetic
tests cover installation, composition, cancellation, invalid/opaque input
rejection, exact rollback, and unchanged entry preservation. List tables outside
the documented grammar, area-script commands outside the documented command set,
and other recipe methods remain blocked, so no title/build row
is promoted.

Direct KH2 `imd`/`imgd`, indexed `imz`/`imgz` and ordered `fac` recipes are now compiled during
repository import from bounded PNG or validated IMGD sources. Indexed palettes,
optional PS2 page swizzle and `0x800` FAC alignment have synthetic coverage, and
the generated payloads pass complete package verification. IMGZ replacement
preserves unselected entries, rejects malformed directories, duplicate selectors
and sparse appends, and rebuilds only in cancellable transaction staging.
[KH2 IMGD, IMGZ and FAC images](formats/kh2-imgd-fac.md).

Root and nested `bbsarc` recipes now become name-selected native transforms.
The experimental BBS PC adapter opens the four explicit HED/PKG partitions,
rebuilds affected ARC containers only in staging, verifies the result and commits
through the journaled installer. Synthetic tests cover replacement, append,
untouched-entry preservation, malformed/link rejection, cancellation, install,
verification and exact rollback. BBS Lua profiles use the same explicit consent,
game-isolated configuration and recoverable transaction as ARC changes. This is
format and transactional evidence only and does not promote the PSP or PC retail
rows. See [BBS ARC containers](formats/bbs-arc.md).

The same bounded PC package engine now opens the exact
`Image/<language>/Recom.hed/.pkg` pair for Re:Chain of Memories. Desktop Play
supports complete existing base-asset and remastered-section replacements,
explicitly consented Lua/DLL profiles, transactional commit, automatic
restoration and restart recovery. A read-only inspection of an owned Steam
`dt` pair recognized 12,689 indexed bundles and 3,952,770,624 stored bytes.
Synthetic tests cover package detection, staging, Play reconciliation and
byte-exact rollback. KH2-specific structured recipes remain rejected before
staging, and no retail package was modified or game launched; no row is
promoted to supported.

When a complete `Image/<language>/Theater.hed/.pkg` pair is present in the
1.5+2.5 collection, it is validated as a shared explicit-only storage partition.
Legacy `package` names select it case-insensitively; unpartitioned operations do
not search it. An incomplete pair fails closed before staging, and its files are
included in the same recoverable snapshot scope as the game-specific pairs.

The Dream Drop Distance adapter opens the four exact
`Image/<language>/kh3d_{first..fourth}.hed/.pkg` pairs under the 2.8 collection.
Desktop Play supports complete existing base-asset and remastered-section
replacements, explicit Lua/DLL consent, transactional commit, automatic
restoration and restart recovery. Read-only inspection of an owned Steam `dt`
installation recognized 21,444 indexed bundles across package lengths totaling
12,345,499,072 bytes. Synthetic tests cover package detection, single-pair
staging, Play reconciliation, Lua consent and byte-exact rollback. DDD-specific
structured recipes remain rejected before staging, and no retail package was
modified or game launched; no row is promoted to supported.

Legacy GitHub dependency declarations in the documented `owner/repository`
form are retained as required, game-scoped native package constraints. Missing,
disabled, incompatible, and cyclic dependencies already block profile planning.
After confirmation, the desktop importer recursively downloads, translates and
verifies the required graph with bounded depth and repository count. It publishes
all packages as one cancelable library change and assigns required dependencies
before the requested mod. Malformed, duplicate, self-referential, mismatched and
cyclic declarations fail without publishing a partial graph.

The desktop library distinguishes eight playable games from the four installation
roots. Profiles store both game and edition; variants must match both. Legacy
collection profiles are preserved but cannot be used for new desktop assignments
or plans until replaced with a game-scoped profile.

On 2026-08-30 the six individual executable paths for 1.5+2.5 and 2.8 were
observed read-only in owned Steam installations. The paths are listed in
the product catalog. Direct Windows launching validates the requested game and
bounded PE executable, then starts that executable without collection-launcher
fallback. Game startup has not yet been tested; Epic layouts and KH3 paths remain
experimental. On Linux the same executables start with the Proton of Steam; this has
only been tested with synthetic files.

On 2026-08-28, Steam builds 15194255 (1.5+2.5) and 15194283 (2.8) were
autodetected and passed the bounded collection-executable PE validation on
Windows. This does not change their researching status: container parsing,
staged output validation, launch testing, and rollback testing remain pending.

On 2026-09-13, the experimental [Unreal PAK adapter](unreal-pak-adapter.md)
connected direct HTTPS `.pak` imports to Birth by Sleep 0.2 and Kingdom Hearts
III profiles. Import requires an explicit game choice and creates a verified,
game-scoped native wrapper. Play stages digest-bound opaque PAKs outside the
installation and transactionally creates only deterministic manager-owned files
under each game's allowlisted `Content/Paks/~mods` directory. Synthetic tests
cover both layouts, profile reuse, deterministic ordering, cancellation,
automatic no-profile restoration, and exact rollback. Public Epic patch
documentation supplies the `_P.pak` priority convention; ordering between
multiple profile PAKs and retail launches remain unverified. Both product rows
therefore remain `researching`.

On 2026-09-08 the same independent PC package engine gained an experimental KH2
adapter for complete existing base-asset and remastered-section replacements.
Synthetic tests cover its six HED/PKG pairs, cancellation, transactional installation and exact
rollback. A read-only inspection recognized all six owned Steam `dt` indexes;
no package was rebuilt and no game was launched. Desktop Play dispatches eligible
KH2 profiles to this adapter. Complete base-asset replacements, top-level
object-entry and selection-table patches, and the narrow
BAR copy subset, including all published symbolic BAR selector identities for
exact opaque entry replacements, treasure-list, command-table, skeleton-table,
local-set, item-table,
shop-table, form-level, enemy level-parameter, character level-up, event bonus,
prize-table, battle-level-table, magic-table, limit-table, voice-table,
enemy-parameter-table, system-parameter-table, attack-parameter-table,
sound-info-table,
weapon-entity-table,
international and Japanese system-message, spawnpoint, area-script, and
synthesis-table recipe subsets are
wired for plaintext, encoded, and encoded-zlib
base assets and existing remastered BAR sections. BAR recipes may be nested up to
16 levels and are rebuilt from the innermost selected entry outward under recursive
entry, payload, and materialized-archive limits. Exact named copy leaves,
compiled spawnpoints, and recursively constructible BAR recipes may append a
missing unlinked BAR entry. A missing nested BAR is initialized in staging with
its declared Default, Player, or Raw motion-set header. Positional, ambiguous,
and structured edits still require an existing base entry and fail before
installation when it is absent. Object-entry, selection-table,
item-table, shop-table, form-level, enemy level-parameter, character level-up,
event bonus, prize-table, battle-level-table, magic-table, limit-table,
voice-table, enemy-parameter-table, system-parameter-table, attack-parameter-table,
weapon-entity-table, and sound-info-table patches compose
by profile priority and preserve
undeclared fields. List tables outside the documented grammar,
area-script commands outside the documented command set,
complex overhaul profiles, and networked randomizers remain
blocked. No row is promoted to supported.
