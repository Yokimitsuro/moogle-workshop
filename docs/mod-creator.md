# How Create mods works

**Create mods** turns the files that the player changes into a mod: a `.khmod` file, or a folder with a
`mod.yml`. This page is about its rules. To make one, read [How to make a mod](making-mods.md).

The game is only read, and the application remembers the folder of each game.

## Extracting a game

The files go to a new folder with the name of the game, as they must be in a mod. A file that is
already there is never replaced, so an extraction that was stopped goes on from there.

All the files of the HD collections are extracted, except the 77 that are empty in the game. The size
of 0.2 and Kingdom Hearts III is only known after opening their PAK files.

The files of 0.2, Kingdom Hearts III and Melody of Memory are encrypted. The application does not
have their keys and does not say where to find them. The player writes the key, which is used at that
moment and never saved. An AES key can have `0x` before its hexadecimal digits. The text of Melody of
Memory can also be written as the hexadecimal digits of its UTF-8 bytes.

## Names of the files

The packages of the HD collections do not have the names of the files, only a digest of each name. The names
are in `crates/adapter-pc/names`. If an update of a game adds a file whose name is not
there, it cannot be extracted, and the page says how many there are.

Most of the names were found by trying words and patterns from the programs and files of
owned games against the digests of their own packages. The rest, about 7 %,
were read in a folder that had been extracted with another tool. Only names were taken from
it, and each one matches a digest in the packages of an owned game.

## How the changes are found

Each extracted file has a date that depends on its path. A file with that date is the
original one. Any other file is compared with the game, byte by byte, and it is left out
if it is the same. So it also works with files that were extracted with another program,
although it takes longer. The bytes that some programs leave to fill the last block of a
file do not count as a change, nor do the files that are empty in the game.

## How the folder is read

The [guide](making-mods.md#where-the-files-go) says where the files go in each game.

- Other folders around the ones of the game do not matter, and `original` and `remastered` can also be
  inside one such as `kh2_first`. A loose `.lua` file goes to `scripts`.
- The videos of the HD collections are known by [their folder](making-mods.md#the-videos-of-the-hd-games),
  which can be inside any other.
- Loose files of 0.2 and Kingdom Hearts III go in a new `.pak`. The `.pak` files load in the order of
  their paths and replace nothing, and the ones of the options load after the ones of the mod.
- The name and the author of a mod of 358/2 Days come from its `mod.ini`.
- An `icon.png`, `icon.jpg` or `icon.webp` next to the files is used as the icon.
- An option that is removed goes to `.removed-options`, which is not read. If it has no files, its folder is
  deleted.
- An option without files is not included. If two options change the same file and both are on, the last
  one in the order of their names is used.
- The groups of the options and the mods that this one needs are written in the page, and are remembered
  with the folder. If the folder has a `mod.yml` made here, they are read from it.

## The folder with a mod.yml

It has the files of the mod, with the same paths as in the game, the icon and a `mod.yml` that copies
each file. The options stay in `options`, and each one is a preference that can be `Disabled` or
`Enabled`. A group is one preference, with `Original` and the name of each option. It is a new folder with
the name of the mod, and it never replaces one that is already there. A `mod.yml` does not have a version:
each change in the repository is a new one.

Programs that do not know the preferences would use all the options at once. In the HD collections, a mod
with options is written as a collection of one game, with `collectionOptional` in each of their files. In
those programs they start off, and can be turned on file by file. Here it is a normal mod.

The page of GitHub does not take files over 25 MB, and a repository should be smaller than 1 GB. When the
mod is larger, the files go in the ZIP files of a release:

- The `mod.yml` and the icon are in `repository`, and the ZIP files in `release`.
- The files that are always used and each option have their own ZIP. If one is larger than 2 GB, it is
  divided into several normal ZIP files.
- The `mod.yml` names them in `download`. In the HD collections it also says where each file goes.
- GitHub does not accept a file over 2 GB, so a mod with one can only be saved as `.khmod`.

## A release that is already published

Only the list of its files is read, and the index of each ZIP file, so nothing large is downloaded. A file
can be chosen if the game has a place for something in it. The other ones are listed apart.

The new folder has only the `mod.yml` and the icon. In `download`, each file has its own name, and the ones
with the same name for the player are one part. It is not available in the HD collections, because
there the `mod.yml` also needs to know which files of the game change.

## What is checked

- Notes, projects of other programs, empty files and names that the game cannot have
  stay out of the mod.
- In the HD collections and Melody of Memory, the files are compared with the installed game. The
  capital letters are corrected, and the page lists the files that the game does not have: they can be
  new, or have a wrong name. The ones that are the same as in the game stay out of the mod. In the HD
  collections, new files need Panacea, and the application asks the player before installing it. The
  videos do not.
- In Kingdom Hearts III and 0.2, the files that were extracted here and did not change stay out.
  Unreal keeps each thing in several files (`.uasset`, `.uexp`, `.ubulk`…), and if one changes, all
  of them go.
- If two files go to the same place, only the first one is used.
- Scripts and DLL files are allowed, but the player has to accept them before playing.

## New versions

The identifier of a `.khmod` comes from its name, its author and its game. Keep the three
and raise the version, and the profiles will know that it is the same mod.

## Limits

- A mod is for one game and replaces whole files.
- 100 options, with names of up to 60 letters.
- 49,900 files and 16 GB for each mod. In the HD collections and the PC ports, 2 GB
  for each file, except the videos.
- The icon must be smaller than 2 MB and 2 million pixels.
