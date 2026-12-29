# PC ports of 358/2 Days and coded

Status: experimental. Importing, installing, changing profile and restoring have been
tried with a published mod of each game, on copies of their folders. The games have not
been started with a profile from this application yet.

These are programs for Windows that run the games without an emulator. They are found
through the list of installed programs of Windows, or chosen by hand. Playing the same
games with your own ROMs is another option; see
[KHMelonMix](khmelonmix-integration.md). Re:coded, the version for the DS, has no port here.

## What can be imported

The mods of the ports have no `mod.yml`: they are folders with files. The importer accepts
them inside a `.zip`, a `.days` file or a Git repository. A folder on the disk has to be
compressed first.

| Game | How the mod is recognised | What it can change |
|---|---|---|
| 358/2 Days | A `mod.ini`, a `.days` project, or folders of the game's mods such as `files/` | Only its own folder |
| coded | One of the folders `hd`, `lang`, `sd`, `data` or `fonts` | Files in those folders |

Programs (`.exe`, `.bat` and others) are never installed. The mods of 358/2 Days can have
libraries in `native/`: the application asks before the first time, like with any other
DLL, and the game only uses them if the player turns on native code. The saved game of
coded, `sd/OFFLINE0.TXT`, is never replaced.

The rules are in `product-catalog/src/ports.rs`, because the importer and the installer
must agree. The installer checks them again.

## 358/2 Days

The game reads each folder of `mods`. A mod of the profile becomes one of them, called
`Name (Moogle 1A2B)`, with the list of its files in `moogle-workshop.txt`.

- The files of the game do not change, so there is nothing to restore.
- The mods of other profiles wait in `.moogle-workshop-mods`, next to `mods`. Changing the
  profile only moves folders, and takes less than a second.
- The order of the profile is written in `saves/mods/order.ini`. The mods of the profile go
  first. The lines of the other mods stay as they were.
- The mods that the player copied to `mods` by hand are not touched, and still work next to
  the profile.
- Every Play checks the files of the profile. If one is missing, the mod is made again. If
  somebody changed or added one inside a folder of ours, Play stops with a message and does
  not delete that work. To change a mod, copy its folder with another name.
- A mod of the profile that was turned off in the game's own page is turned on again by the
  next Play. Turn it off in the profile instead.

## coded

The game has no folder for mods, so they replace its files through the
[transaction engine](filesystem-transactions.md), which keeps the originals. They come back
when the profile changes, when playing without mods, or from Settings.

- When two mods change the same file, the one with more priority wins. The files are not
  mixed, and that includes the index `sd/A0000001.TXT`.
- Files that are equal to the ones of the game are left alone.
- If an update of the game writes a new version of a file, that version stays.

## Speed

On 2026-12-29, on an SSD and with made-up files:

| Step | Time |
|---|---|
| 358/2 Days: 1,500 files (400 MB), first time | 0.4 s |
| 358/2 Days: the same profile again | 0.1 s |
| 358/2 Days: play without mods | less than 0.1 s |
| coded: 62 files, first time | 0.3 s |
| coded: 3,000 files, first time | 10 s |
| coded: put 3,000 files back | 3.4 s |
