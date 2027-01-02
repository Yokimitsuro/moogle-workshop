# Automatic preparation before Play

Library and Profiles share one native `run_profile_launch` command. The native
job holds the application job slot and library metadata lock through preparation
and process creation. No separate renderer launch call can race that job.

1. Validate the requested individual executable and profile game.
2. Reject interrupted journals, unreadable metadata, running games and unsupported
   profile capabilities. Preparation never executes mod scripts.
3. Verify packages and compute an ordered, content-based selection receipt.
4. If the committed receipt matches, rehash installed destinations without a rebuild.
5. Otherwise validate all proposed targets before restoring the preceding snapshot,
   then build and install from originals through the existing transaction engine.
6. Launch only after success and a final cancellation/process/store check.

KH1, Re:Chain of Memories, KH2, BBS and Dream Drop Distance profiles containing direct Lua operations have an explicit consent step
before download/staging of optional [LuaBackend Hook](lua-backend-integration.md).
The runtime, generated configuration and priority-ordered scripts participate in
the same transaction as assets. They execute in the game only after launch, with
the external runtime's permissions rather than the independent worker's limits.

Required direct copy/add targets missing from native HED/PKG indexes can be
streamed to immutable, content-keyed Panacea data overlays outside the game
installation. A structurally valid existing
runtime is reused. If Panacea is absent, Play presents a native-runtime review and,
only after explicit approval, downloads and verifies a pinned official release.
Its allowlisted loader, dependencies, settings and profile content are committed
and restored transactionally. Independently
constructible missing root BAR recipes are materialized and verified before the
previous profile is restored, then published into the selected immutable cache.
Supported recipes for existing archives and remastered sections use the same
bounded overlay path when the current HED/PKG containers are validated originals.
Supported root list patches and exact copy-original operations are also
materialized there, so later activation, removal and cancellation do not require
whole-container restoration. Legacy native snapshots fall back to one native
transition rather than stacking an overlay on modified container data. Subsequent
profile activation switches only the small runtime configuration and rehashes the
selected cache. Playing without a profile no longer restores or deletes hundreds
of overlay payloads; an older snapshot pays that cost once through the normal safe
restore path.

### Speed of a change

- Prepared files are keyed by what determines their bytes (ordered operations,
  plugins, game and, when a recipe reads them, the original files), not by the
  runtime settings. Rewritten settings never cause a rebuild.
- Packages, prepared files and cache verification use up to 12 threads. Every
  package keeps its parsed directory, and direct files are hashed while they are
  written straight to their final place in the unpublished cache.
- Files that an earlier prepared profile already holds are shared with a hard
  link after their hash is verified, so adding or removing one mod costs only the
  files that differ. Native plugins and their settings are never shared, because a
  plugin can change its settings while the game is open. Those settings, and the
  notes that it leaves there, stay until the mods of the profile change.
- Prepared files are not flushed one by one. They are a cache: a power failure
  can only leave a folder that fails verification and is rebuilt.
- A file of a mod is read in pieces of 32 KiB, and up to 4 MiB if it is large. With
  several threads and only small pieces, a mechanical disk reads 5 times less.
- If the game already has the profile, only the installed files are looked at. The
  mods, which can have gigabytes, are read when something is going to be installed,
  and before taking the current profile out.
- The videos of the HD collections have their own record. Changing another mod of the
  profile does not copy them again, and they stay while another game of the same
  collection is played with a profile that has no videos.
- An installed file of 8 MiB or more is not read again until its size or its
  [date](filesystem-transactions.md#large-files) changes.
- After a committed change, the six most recently used caches and the newest of
  each installation stay; older ones are deleted.

No profile or an entirely disabled supported profile restores its owned changes
before launch. Launching an unsupported game in the collection does not restore
another game's managed snapshot.
Unsupported enabled profiles for other games fail explicitly. Restoration remains
in Settings for interrupted jobs, including when profile/package metadata is gone.

## Steam

Steam can stay open. For a conventional
`steamapps/common` installation, bounded known-product manifests must positively
match that installation, use the conservatively accepted StateFlags value `4`,
and show no unfinished download/staging byte counts. This is a strict whitelist,
not a complete interpretation of Steam's undocumented states; unknown states fail
closed. The exact manifest snapshot is checked again before commit/replacements
and launch. The manager never edits Steam metadata or terminates Steam.

These checks and destination hashes do not create an OS-level exclusion against
Steam starting an update at an arbitrary moment. Keep game updates/verification
stopped during preparation. A running Epic launcher blocks every installation that
is not proven to belong to Steam, until an equivalent store-specific update check exists.
The PC ports, Melody of Memory and the launcher of Epic for Mac are exceptions, explained in
[Safety while the game changes](desktop-installation.md).

## Cancellation and validation

Cancellation is cooperative and stops game launch. A restoration already in
progress must finish; cancellation after a committed snapshot stops launch but
does not undo that completed installation. If a switch fails after restoration,
the game may be back on originals; the error is shown and launch is blocked.
External edits are never overwritten to force recovery.

The one exception is the shared runtime configuration (`LuaBackend.toml` and
`panacea_settings.txt`). Another mod manager can rewrite both when it starts a game, so
a changed copy is expected: it is kept as the new original, the rest of the previous
profile is restored, and Play continues. Game containers stay strict.
