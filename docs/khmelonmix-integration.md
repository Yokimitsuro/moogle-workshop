# KHMelonMix integration

## Scope

Moogle Workshop can install and launch the official KHMelonMix release for 358/2 Days and
Re:coded, on 64-bit Windows and Linux and on macOS. The integration is optional. It never
downloads, uploads, or modifies user-owned Nintendo DS ROMs. The only copies are
the local ones that a profile with mods needs, described below.

The implementation follows the installation layouts documented by the public
release without using source code from another mod manager:

- **Integrated with the collection** backs up the current collection launcher,
  installs the release launcher at the collection root, and installs
  `MelonMix.exe` under `Image/melon`.
- **Without the collection** installs every regular file from the official ZIP
  into a user-selected empty directory. On Linux and macOS this is the only way. The program
  is `MelonMix.AppImage` on Linux and `MelonMix.app` on macOS.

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
the collection launcher must exist on Windows and Linux. On Linux the program must be a type 2 AppImage for
x86-64. On macOS it must be for Intel and Apple processors. A failed check stops before installation.

The desktop checks for updates independently from the signed Moogle Workshop
updater. An available KHMelonMix version is shown in Settings and is installed
only after explicit user activation.

## Transaction and recovery boundary

Release files, the visible collection-launcher backup, and optional assets are
written through the transaction engine. Staging is verified before commit,
existing destination bytes and digests are recorded, and committed operations
can be rolled back in reverse order. Cancellation is allowed during download
and staging; rollback itself is deliberately not cancellable.

Each scope accepts one committed operation. Updating, installing again, and
reinstalling assets therefore restore the previous operation first and then
install the new files, so removal always returns to the files that existed
before the first installation. Cancellation ends when that restoration starts,
because stopping there would leave no working program. If the KHMelonMix folder
was renamed or deleted, the same steps still work: replaced originals are put
back, and the renamed folder, its ROMs, and its saves are never touched.

The collection launcher backup is named:

```text
KINGDOM HEARTS HD 1.5+2.5 Launcher backup.exe
```

Installation, update, asset replacement, and removal fail closed while a game or
`MelonMix.exe` is running. The Epic client also blocks them, unless the Steam
manifest proves that Steam owns the collection. On a Mac only KHMelonMix has to be closed,
because its folder is not the one of the other games. Steam may remain open, but its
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
When a configured `MelonMix.exe` is no longer in its folder, Settings names the
folder to put back, or to install again, instead of reporting the ROM folder that
went missing with it.
Before every launch, the installation, executable, configured directory, and
selected ROM are validated again. The executable is started directly with an
absolute path; no shell command is involved.

## Mods

A profile with mods never touches the ROM of the player. The
`adapter-ds` crate copies it, puts the files of the mods in the copy, and
KHMelonMix opens that one. Without mods, or without a profile, it opens the
original.

- The mods of 358/2 Days are `.days` files. The import makes one package with two
  variants: one for the ROM and one for the PC port, so the same mod is added once and
  works in both. The player chooses whose profiles get it.
- The mods of Re:coded are `.recoded` files, with the same format. They are only for the
  ROM. The ones made with the American game also work in the European one, because their
  files have the same names.
- A new file goes in the place of the original when it fits. Otherwise it goes
  after the last one, and the table of files points there. The game can grow up to
  512 MiB, the biggest cartridge.
- When two mods change the same file, the priority of the profile decides.
- A mod that changes a file that the ROM does not have stops the preparation, and
  the error names the file.
- Changes to the program of the game (`arm9`, overlays) are left out, and the
  import says so.

The copies are in `khmelonmix-profiles`, inside the folder that the player chose
for the mods, or in the application data folder. They are about 256 MB each. A copy
is only made again when the mods, the original ROM, or the copy itself change, so
playing again takes no time. It is written with a temporary name and renamed when
it is complete.

The emulator keeps the saved game with the name of the ROM, so each profile with
mods has its own. The first time it is a copy of the one of the player, which never
changes. If `melonDS.toml` has a folder for the saved games, it is used too. On Linux
that file is in `~/.config/khDaysMM`, and on macOS in `~/Library/Preferences/khDaysMM`. The
saved games follow the mods when their folder changes, and they stay when a profile is
deleted. The copy of the ROM does not.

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
beside the program, and included in the same recovery model as release files.

## Platform status

Automatic installation works on Windows and Linux for x86-64, and on macOS. Other
systems report the limitation without downloading or modifying files. This integration
stays experimental until both layouts, launches, updates, and rollback have been
validated on user-owned installations and hardware.
