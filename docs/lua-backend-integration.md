# Optional native runtime integration

## Scope and status — 2026-09-12

The user approved this optional runtime instead of waiting for the independent
memory worker to reproduce its compatibility. Desktop Play now routes direct
`scripts/<name>.lua` operations in KH1, Re:Chain of Memories, KH2, BBS FINAL MIX or Dream Drop Distance PC profiles to this
integration. Files in `scripts/io_packages/` are supported too: they are the DLLs
and Lua modules that a script loads with `require`, and the `.txt` and `.json` files next to them. Direct `dlls/<path>` and `dll/<path>` targets are also supported as
explicitly consented native profile files: AMD64 DLL plugins plus bounded `.cfg`,
`.ini`, `.json`, `.toml` and `.txt` companions. Anything else in those folders is data that
a plugin reads, and is served like the other loose files, except for programs such as `.exe`
and `.bat`, which are refused. Direct copy/add targets that
are absent from the selected game's HED/PKG indexes can use Panacea as bounded
manager-owned data overlays. A compatible existing installation is reused;
otherwise Play offers to install a pinned official Panacea payload as part of
the profile transaction.
Existing remastered replacements and Lua can share a profile; a script-only,
plugin-only or data-overlay-only profile is also accepted. Other games, other
files or folders inside `scripts/`, other native targets and recipe types outside the documented adapter
subset remain unsupported.
No partial profile is launched to hide an unsupported operation.

This is experimental. The automated tests use invented executables, loaders, containers and
scripts, and never start a game. [What works in each game](compatibility-matrix.md) says what
has been tried in the real ones.
The independent restricted worker remains separate and is not enabled by Play.

## Consent, download and ownership

1. Play verifies the complete profile and existing installation before returning
   a Lua review. Review/import alone never downloads a runtime or runs scripts.
2. A separate unchecked acknowledgement names the mods that run code and explains
   that they run inside the game, can open files or use the network, and that
   saves should be backed up. Their scripts and plugin files, the loader versions
   and the files to be replaced are listed under **Technical details**, folded.
   Only an explicit Authorize and play click continues.
3. Consent binds the ordered operations/content hashes, profile, game, edition,
   package language, executable hash, root, original loader/config hashes and
   runtime version/hash. A committed identical selection is rehashed and reused
   without rebuilding.
   After a successful Play, the approved code is remembered in
   `approved-code.json`, next to the library: one entry per script, module,
   plugin file and loader, each with its game, name, SHA-256 and the mods that brought it.
   Mod names are only for display; they never decide. A later selection skips the
   review only when every item it would run, download or temporarily replace has
   its own entry. Otherwise the whole review appears again and marks the mods
   that are new or changed. Order, mods without code and rewritten settings do not matter. A review
   that was not accepted, or a Play that failed, records nothing. A missing,
   damaged or oversized file approves nothing. **Settings > Approved mods**
   lists the mod names, folded, and forgets every entry.
4. If no compatible existing runtime is present, download the required pinned
   releases directly from their public repositories, with bounded HTTPS
   redirects, 10-second connect and 120-second total timeouts, cancellation
   checkpoints, size limits and mandatory SHA-256 checking.
   A stalled network read can delay cancellation until the timeout. Only a
   verified complete archive enters the application cache; partial downloads do
   not block retries. The DLL is not bundled or executed by the manager.
5. In standalone mode, stage `DBGHELP.dll` (`DINPUT8.dll` on Linux and macOS), an independently generated
   `LuaBackend.toml` and `.moogle-lua-kh1/profile.lua` in the same transaction as
   affected HED/PKG pairs.
   The directory name is retained for compatibility with already journaled KH1
   snapshots. The generated config points only the selected KH1, Re:Chain of Memories, KH2, BBS or Dream Drop Distance
   executable at that absolute owned directory and specifies empty script lists
   for every other game. It does not load unrelated scripts from Documents or
   consume another manager's configuration.
   The modules go to `.moogle-lua-kh1/io_packages/`, the folder where LuaBackend
   looks for them, in the same transaction. They keep the letters of their name,
   and folders are allowed because `require "socket.core"` reads `socket/core.dll`.
   A `.dll` needs a valid AMD64 PE32+ header and a `.lua` must be valid source; the
   manager does not load them. The limits are 512 files, 64 MiB for each DLL, 256 KiB
   for each Lua file and 256 MiB in total. A DLL or Lua file that the manager did
   not install there stops the profile. Other files can stay, because a module may
   save its own settings; they are not removed with the profile.
6. A structurally valid existing Panacea `DBGHELP.dll` (`version.dll` on Linux and macOS) and
   `panacea_settings.txt` with exactly one non-empty `mod_path` can be reused for
   native plugins and data overlays. Lua profiles additionally require a valid
   `LuaBackend.dll`.
   Present runtime DLLs must be bounded AMD64 PE32+ library images. Their exact
   hashes and the original settings hash are bound into consent and rechecked
   before commit. Existing runtime DLLs are never replaced or executed by the
   manager.
7. If a profile needs Panacea and none is present, Play requires a separate,
   unchecked native-runtime acknowledgement. After approval it downloads the
   immutable official `release2-1691` archive, verifies its 80,524,149-byte size
   and SHA-256, and extracts only an exact allowlist: the AMD64 Panacea DLL plus
   thirteen pinned runtime dependencies. Every selected file has an independent
   size and SHA-256 check; the loader also receives bounded PE validation.
   Scripts additionally download the pinned LuaBackend archive and install its
   verified DLL under the Panacea plugin name. Loader, dependencies, generated
   settings, Lua configuration and game containers enter one transaction. Profile
   plugins and overlays are published atomically to an inactive application cache
   before that transaction selects them. A changed or incomplete loader state fails before restoration.
   Playing without the profile restores the prior files and removes manager-added
   files. The full upstream archive is cached but not bundled or redistributed.
8. Approved native profile files are materialized in an immutable, content-keyed
   application cache, or the chosen [mods folder](library-profiles.md), outside the game
   installation under
   `<profile-cache>/<content-key>/content/<game>/dll/<relative-path>`; both legacy
   `dlls/` and runtime `dll/` manifest prefixes normalize to that single tree. Every relative
   component is validated and traversal is rejected. The manager verifies the
   reviewed size/hash and every DLL's AMD64 PE32+ header without loading it.
   Companion configuration files are restricted to `.cfg`, `.ini`, `.json`,
   `.toml` and `.txt` and 4 MiB each. Bounds are 512 files, 64 MiB per DLL and
   256 MiB total. The data of the plugins has the bounds of the overlays below.
   It transactionally changes only `mod_path` in `panacea_settings.txt`, preserving
   the other lines, so Panacea reads the selected game's cached plugin set. The
   cache is published atomically before the settings transaction can activate it,
   and every cached file is rehashed before an unchanged profile is reused. The
   exceptions are the settings of the plugins and the new files without code that
   they leave in `dll`, such as a `.log`: they stay as the plugin wrote them. An unknown
   DLL there, or any other changed, missing or extra file, discards the cache. It is
   rebuilt from the verified packages, and the settings return to the packaged version.
   Returning to vanilla restores the exact previous settings bytes without walking
   every cached payload. If another manager rewrote `panacea_settings.txt` or
   `LuaBackend.toml` in the meantime, its version is kept instead, together with
   the runtime files it may now rely on. A plugin profile never silently falls back to standalone
   LuaBackend.
9. Required direct copy/add targets missing from the native HED/PKG indexes are
   streamed into the selected immutable cache at `<game>/<virtual-path>`. Profiles launched
   through Play use that same bounded cached overlay tree for existing direct replacement
   targets instead of rebuilding whole game containers, including data-only
   profiles. Supported archive recipes for an existing base asset or remastered
   section are decoded into a bounded temporary file and fully materialized as an
   overlay when the validated containers are still original. Supported root list
   patches are compiled against that validated original and same-table patches
   compose in low-to-high profile order. Exact copy-original operations likewise
   copy the resolved decoded source into the overlay. A legacy committed snapshot
   that owns HED/PKG files keeps the native path for that one transition,
   preventing an overlay from being based on already-patched data. A missing root BAR may
   use the same destination when its final recipe is independently constructible
   from exact named copy leaves, compiled spawnpoints, or further constructible
   BARs. A preceding immutable replacement may also provide the verified BAR base
   for its later recipe. Overlay output is fully materialized, bounded and hashed
   before the cache is atomically published. Only the small runtime configuration
   participates in the game installation transaction; legacy snapshots are still
   restored safely once. Bounds are 50,000 files, 2 GiB per file and 16 GiB total.
   Same-path conflicts preserve profile precedence. A missing conditional target
   is skipped instead. Equivalent required direct replacements scoped to known
   physical package partitions use the same logical overlay, also when they are
   conditional or change an archive, so packages of several gigabytes are not rebuilt.
   The original is read from the named package, or from the others if it is not there.
   Conflicting per-partition payloads retain strict native validation. Root recipes
   that need an unavailable entry also retain strict adapter validation. Data-only
   overlays request runtime authorization only when Panacea must be installed.
   Settings and HED/PKG changes commit or roll back as one transaction. Existing unmanaged
   files in the reserved manager tree fail closed before restoration or staging.
10. Other existing regular `DBGHELP.dll` (`DINPUT8.dll` on Linux and macOS) and
   `LuaBackend.toml` files are listed in a
   replacement review with an unchecked acknowledgement.
   Their exact bytes are backed up by the same recoverable transaction before
   replacement. Configuration is opaque: it is not parsed, executed or adopted.
   Originals are bounded to 64 MiB per file and hashed before consent, checked
   again before staging and at transaction preflight. A changed file revokes
   approval. Profile switches preserve the first journaled originals, not our DLL.
   The notice explains that the loader/configuration is shared by the collection.
   `DINPUT8.dll` (`DBGHELP.dll` on Linux and macOS), links and unknown owned-directory entries still
   block replacement; these require their original installer's removal workflow.
   `lua54.dll` is only a library that other loaders leave there: it is never read or changed.
11. Turning mods off, choosing no profile and pressing Play restores owned files,
   including any previous loader/configuration and its previous script behavior.
   Cancellation during commit also restores them; interrupted journals are
   recoverable without profiles or packages. Empty created directories are removed
   non-recursively; unrelated files are preserved. Backups/journals and the verified
   download cache are retained. Existing installation directories are not removed.

Pinned release: **v1.9.1-hook**, `DBGHELP.zip`, 440,843 bytes, SHA-256
`61889ff6f7af080d9f65db8c5ded8e3521311999aaa23e2b62d9cf172d818fd0`.
The expected archive has two entries; the native DLL is 935,424 bytes. The
release's sample configuration is not installed. The archive was inspected in
memory during research, without installation or execution.

Pinned Panacea release: **release2-1691**, one archive of 80,524,149 bytes, SHA-256
`6e88976744a0fba13f605357238e88285e86ce8c092d2434b935d3feb4ac6eb2`. Only the fixed
loader/dependency allowlist is retained after full-archive verification.

## Script behavior and limitations

The generated profile dispatcher uses LuaBackend's real host APIs and hooked
game callbacks, not a fabricated identity in our worker. Scripts have separate
global environments. Same-path conflicts keep the highest-priority mod; remaining
scripts initialize and receive frame callbacks from low to high priority so that
the topmost mod writes last. No script is evaluated during compilation/review.
Bounds are 128 scripts, 256 KiB per UTF-8 source, 4 MiB in total.

The selected game is part of every remembered approval and the generated configuration.
A game approval cannot be reused for another game, and switching games restores the prior
snapshot before staging the newly selected game's configuration.

A callback error stops subsequent profile callbacks and logs the offending script
in the backend console. Earlier memory writes cannot be rolled back; restart the
game before retrying. There is no desktop runtime-error IPC yet. This is not a
sandbox, an infinite-loop deadline, or protection from a native crash. The native
runtime and scripts run with the game's permissions, which is why consent and
trusted mods are required. This integration does not validate every script offset
for the user's build and does not guarantee correctness of any individual mod.

Panacea data overlays are deliberately limited to complete files: the ones of a mod, and the
ones that can be fully made from a recipe before the game starts, also when the game
already has that file. They do not guess native HED/PKG entries, delete arbitrary files, import arbitrary loader
files, or repair incomplete/foreign loader installations. Structured recipes
without a complete base fail before restoration.
The [seeds of Archipelago](archipelago.md) use this integration for their scripts. The
exchange of items with the client has not been tried in the real games yet.

## Primary references

- [Standalone runtime](https://github.com/Sirius902/LuaBackend)
- [Author's installation contract](https://github.com/Sirius902/LuaBackend/blob/hook/INSTALL.md)
- [Author's API documentation](https://github.com/Sirius902/LuaBackend/blob/hook/DOCUMENT.md)
- [Pinned release and original source](https://github.com/Sirius902/LuaBackend/releases/tag/v1.9.1-hook)

LuaBackend identifies its license as GPL-3.0 and Panacea identifies its license as
Apache-2.0. The binaries are fetched separately from their official releases, not
embedded into or copied into this repository. No third-party manager source, assembly,
extracted game data or executable was used.
