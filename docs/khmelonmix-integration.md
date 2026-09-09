# KHMelonMix integration

## Scope

Moogle Workshop can install and launch the official Windows x86-64 KHMelonMix
release for 358/2 Days and Re:coded. The integration is optional and remains
independent from profile composition. It never downloads, copies, uploads, or
modifies user-owned Nintendo DS ROMs.

The implementation follows the installation layouts documented by the public
release without using source code from another mod manager:

- **Integrated with the collection** backs up the current collection launcher,
  installs the release launcher at the collection root, and installs
  `MelonMix.exe` under `Image/melon`.
- **Without the collection** installs every regular file from the official ZIP
  into a user-selected empty directory.

Reference: <https://github.com/vitor251093/KHMelonMix/releases/tag/v0.9.3>

## Release and update trust

Version 0.9.3 remains pinned by exact URL, archive byte length, SHA-256 digest,
ZIP layout, entry sizes, executable digest, and PE architecture. Update checks
query only the official GitHub Releases API with redirects disabled and bounded
metadata. A future archive is accepted only when GitHub publishes its SHA-256
digest and its tag, page, asset name, and download URL follow the expected
official repository layout.

All archives have entry-count, expanded-size, per-file size, enclosed-path, and
duplicate-path limits. `MelonMix.exe` must be a Windows AMD64 PE32+ program and
the collection launcher must exist. A failed check stops before installation.

The desktop checks for updates independently from the signed Moogle Workshop
updater. An available KHMelonMix version is shown in Settings and is installed
only after explicit user activation.

## Transaction and recovery boundary

Release files, the visible collection-launcher backup, and optional assets are
written through the transaction engine. Staging is verified before commit,
existing destination bytes and digests are recorded, and committed operations
can be rolled back in reverse order. Cancellation is allowed during download
and staging; rollback itself is deliberately not cancellable.

The collection launcher backup is named:

```text
KINGDOM HEARTS HD 1.5+2.5 Launcher backup.exe
```

Installation, update, asset replacement, and removal fail closed while a game,
the Epic client, or `MelonMix.exe` is running. Steam may remain open, but its
installation metadata is checked before and immediately before commit.

Older partial integrations are not treated as complete merely because an
executable exists. They must pass through the current recoverable setup flow.

## ROM and library boundary

The user selects a directory containing `days.nds`, `recoded.nds`, or both.
Files remain in that directory and are inspected read-only using bounded,
structural Nintendo DS header checks. The selection belongs to the active
KHMelonMix installation rather than a PC collection, so standalone installs
work without a configured collection.

Detected ROMs appear as individual games in Library and can be launched there.
Before every launch, the installation, executable, configured directory, and
selected ROM are validated again. The executable is started directly with an
absolute path; no shell command is involved.

## Optional assets

The upstream release links to optional audio and video assets through a hosted
folder rather than a stable, hashed archive. Moogle Workshop therefore exposes
two explicit actions: one opens that exact official Drive link, and the other
finds the newest matching ZIP or extracted `assets` folder in the operating
system Downloads directory and installs it automatically in the active
KHMelonMix layout. It does not automate an unverifiable folder download and it
does not ask the user to choose an installation destination.

Selected assets reject symbolic links, special files, escaping paths, excessive
file counts, and excessive total size. They are then staged, hashed, installed
beside `MelonMix.exe`, and included in the same recovery model as release files.

## Platform status

Automatic installation is limited to Windows x86-64. Other platforms report
the limitation without downloading or modifying files. This integration stays
experimental until both layouts, launches, updates, and rollback have been
validated on user-owned installations and hardware.
