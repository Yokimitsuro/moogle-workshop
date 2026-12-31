# Unreal PAK profile adapter

Status: experimental. The complete import, Play reconciliation, transaction,
verification, and rollback lifecycle has synthetic coverage for Birth by Sleep
0.2 and Kingdom Hearts III. A retail-game launch has not yet been validated.

## Import boundary

A direct HTTPS or local `.pak` is treated as opaque data. The local picker also
accepts a ZIP containing multiple PAK files. The importer requires the user to
choose Birth by Sleep 0.2 or Kingdom Hearts III, enforces file-count and byte
limits, records SHA-256 digests, and creates a native `.khmod` wrapper. The
wrapper contains one verified `add` operation per PAK and stores the original
PAK bytes without recompressing them. No executable code is run during import.

The game choice is part of the generated package identity. The same bytes may be
imported independently for both games without silently changing their target.
After full native package verification, the wrapper is published to the library
and participates in normal profile assignment, ordering, and dependency checks.

## Installation boundary

The adapter accepts native targets of the form `unreal-pak/<sha256>.pak`. The
action must be `add`, its package source must end in `.pak`, and its size and
digest must match the target.

It also accepts the videos, which are not inside the PAK files: `.usm` and `.mp4`
files in `Content/CriMovie` and `Content/Movies` of the game. They replace the ones
of the game, which come back when the profile is taken out. If the store writes one of
them again, that one stays, and playing with the profile installs the mod again.

Every other operation fails before the current profile is restored or the game
installation is modified.

Managed files are written only below one of these allowlisted directories:

- `KINGDOM HEARTS 0.2 Birth by Sleep/Content/Paks/~mods`
- `KINGDOM HEARTS III/Content/Paks/~mods`

Destination names contain the deterministic plan position, package identity,
and content digest and end in `_P.pak`. Epic's public patch documentation states
that this suffix gives patch PAKs priority over base PAKs. Moogle Workshop assigns
increasing positions in the resolver's low-to-high precedence order. Ordering
between multiple patch PAKs remains experimental until it has been confirmed in
retail launches.

Before Play, the exact game executable is structurally validated and hashed.
All content is streamed into staging outside the installation, rehashed, and
checked again before a durable filesystem transaction creates the managed files.
Cancellation before commit leaves the installation unchanged. Interrupted
commits are recoverable through the transaction journal. Selecting another
profile or no profile removes only manager-owned files and restores the previous
snapshot exactly.

User-created PAKs and names outside the `Moogle_*_P.pak` contract are never
claimed, replaced, or removed by this adapter.

## Reading the PAK files of the game

**Create mods** can [extract](making-mods.md#encrypted-games) the files of the game, with the key that
the player writes, and put the changed ones in a new PAK. See the [format](formats/unreal-pak.md).

- Only the PAK files of the game are read, the ones with `-WindowsNoEditor` in the name. The mods
  that the player has are left out. When an update has the same file, the newest one is used.
- The whole list of files is checked before anything is written.
- The new PAK is not encrypted. The game also reads those.
- It has been tried with a real PAK that is not encrypted, and with invented ones that are. The
  encrypted files of a real game have not been tried yet.
