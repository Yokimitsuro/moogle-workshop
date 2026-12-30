# Games with loose files: the PC ports and Melody of Memory

Status: experimental. Importing, installing, changing profile and restoring have been
tried with a published mod of each port, on copies of their folders, and with invented files
in Melody of Memory. The games have not been started with a profile from this application yet.

The ports of 358/2 Days and coded are programs for Windows that run the games without an
emulator. They are found
through the list of installed programs of Windows, or chosen by hand. If the one of 358/2 Days is
not installed, **Settings** downloads the last installer that its author has on GitHub, checks it and
opens it; on the other systems it opens the page. Playing the same
games with your own ROMs is another option; see
[KHMelonMix](khmelonmix-integration.md), and it uses the same `.days` mods. Re:coded, the
version for the DS, has no port here.

Melody of Memory is made with Unity, and its files are loose in the folder of the game.

## What can be imported

The mods of these games do not need a `mod.yml`: they are folders with files. The importer accepts
them inside a `.zip`, a `.days` file or a Git repository. A folder on the disk has to be
compressed first.

| Game | How the mod is recognised | What it can change |
|---|---|---|
| 358/2 Days | A `mod.ini`, a `.days` project, or folders of the game's mods such as `files/` | Only its own folder |
| coded | The folder `hd` or `sd`, or `lang` when the others are `data` or `fonts` | Files in those folders |
| Melody of Memory | One of the folders `AssetBundles` or `Sead` | Files in `AssetBundles`, `Data`, `Japan`, `Sead` and `World` |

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
- The order of the profile is written in `saves/mods/order.ini`, where the first mod wins. The
  mods of the profile go first, unless the player mixes them with the ones that were there.
- The files of the mods that the player copied to `mods` by hand are never changed.
- Every Play checks the files of the profile. If one is missing, the mod is made again. If
  somebody changed or added one inside a folder of ours, Play stops with a message and does
  not delete that work. To change a mod, copy its folder with another name.
- A mod of the profile that was turned off in the game's own page is turned on again by the
  next Play. Turn it off in the profile instead.

### The mods that the player already had

The mods that were already in `mods` are in the list of the profiles of the game, with the
name of their `mod.ini` or of their folder, and in the page of mods. If there is no profile yet, the application makes one
the first time, so they can be seen. If the player deletes it, it does not come back.

- They are on or off as the player left them. Each profile can say something else, and only
  `saves/mods/order.ini` changes for that, on the next Play.
- They can go up and down among the mods of the profile. The ones without a place go last, in
  the order of the game.
- How each one was before is kept in `.moogle-workshop-mods/before.ini`, and their order in
  `order.txt`. It comes back with a profile that does not say anything about it, when playing
  without a profile and when restoring the game.
- A later change in the game's own page counts more than what was written down.
- Folders that start with a dot, or that have a `.ignore` file, are not listed. The game does
  not read them either.

## coded

The game has no folder for mods, so they replace its files through the
[transaction engine](filesystem-transactions.md), which keeps the originals. They come back
when the profile changes, when playing without mods, or from Settings.

- When two mods change the same file, the one with more priority wins. The files are not
  mixed, and that includes the index `sd/A0000001.TXT`.
- Capital letters do not matter, also in Linux: `hd/SORA.PNG` replaces `hd/Sora.png`, and the
  file keeps the name of the game.
- Files that are equal to the ones of the game are left alone.
- Files that the player changed by hand count as the originals. They cannot be listed as mods,
  because nothing says which mod they came from.
- If an update of the game writes a new version of a file, that version stays.

## Melody of Memory

It works like coded: the files of a mod replace the ones in
`KINGDOM HEARTS Melody of Memory_Data/StreamingAssets`, and the originals come back. The
game must be closed, but the Epic launcher can stay open: it starts the game, because the game
checks the account of the player.

Most of the files of `AssetBundles` are [encrypted](formats/mom-bundle.md). The game expects each
one as it was, so a mod must have it encrypted too. **Create mods** does it with the key that the
player writes. Installing a mod never needs the key.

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
