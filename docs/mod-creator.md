# Making a mod

**Create mods** turns the files that you change into a mod, which can be a `.khmod` file
or a folder with a `mod.yml`. It is optional, and it does not edit models or textures:
use other programs for that.

1. Choose the game.
2. Press **Extract game** and choose where to save its files. If you already have
   your files, choose their folder instead.
3. Change the files that you want, in that folder. Leave the others as they are.
4. Press **Find my changes**. Only the files that you changed go into the mod.
5. Add options, if the mod needs them.
6. Write the name, the author and the version, and choose an icon if you want.
7. Save the `.khmod`, create the folder with `mod.yml`, or add the mod to your library to
   try it in a profile.

The game is only read. The application remembers the folder of each game.

## Extracting a game

In the HD collections, Kingdom Hearts III and Melody of Memory, the files are inside packages
or encrypted. These are the sizes, more or less:

| Game | Original files | With HD pictures and sounds |
|---|---:|---:|
| KH Final Mix | 4 GB | 24 GB |
| Re:Chain of Memories | 2 GB | 14 GB |
| KH II Final Mix | 9 GB | 46 GB |
| Birth by Sleep Final Mix | 3 GB | 20 GB |
| Dream Drop Distance HD | 3 GB | 54 GB |
| Melody of Memory | 8 GB | |

All the files of these games are extracted, except the 77 that are empty in the game. The size
of 0.2 and Kingdom Hearts III is only known after opening their PAK files.

The files go to a new folder with the name of the game, as they must be in a mod. If
you stop, extract to the same place again and it goes on from there. A file that is
already in the folder is never replaced, so your changes are safe. To get an original
file back, delete yours and extract again.

### Encrypted games

The files of 0.2, Kingdom Hearts III and Melody of Memory are encrypted. The application does not
have their keys and does not say where to find them: the player writes the key, and only to
extract the game. It is never saved.

- 0.2 and Kingdom Hearts III use an AES key of 32 bytes. It can be written in hexadecimal, with or
  without `0x`, or in Base64. It is the same in Steam and in Epic.
- Melody of Memory uses a text. It can be written as it is, or as the hexadecimal digits of its
  UTF-8 bytes. It is also needed to save a mod with files that are open, because the game only
  reads them encrypted.

Without the key, a mod can still be made from the files that the player already has.

### Names of the files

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

## How the folder must be

| Game | Folder |
|---|---|
| HD collections | Each file in the same folder as in the game, such as `obj/P_EX100.mdlx`. The HD parts go in `remastered/<file>/`. |
| Kingdom Hearts III and 0.2 | The `.pak` files, which load in the order of their paths. Or loose files in the same folders as in the game, such as `KINGDOM HEARTS III/Content/`: they go in a new `.pak`. |
| 358/2 Days, PC port | The folder that you would put in `mods`. The name and the author come from its `mod.ini`. |
| coded, PC port | The folder with `data`, `fonts`, `hd`, `lang` or `sd` inside. |
| Melody of Memory | The folder with `AssetBundles`, `Data`, `Japan`, `Sead` or `World` inside. |

Other folders around these ones do not matter, and `original` and `remastered` can
also be inside one such as `kh2_first`. A loose `.lua` file goes to `scripts`.

An `icon.png`, `icon.jpg` or `icon.webp` next to the files is used as the icon.

## Options

An option is a part of the mod that each player turns on or off in a profile, such as
another colour or other voices. They are off at the start.

Each option is a folder inside `options`, next to the files of the mod. The name of the
folder is the name of the option, and its files go in the same places as the ones of the
mod:

```text
obj/P_EX100.mdlx
options/Blue suit/obj/P_EX100.mdlx
options/Blue Keyblade/obj/W_EX010.mdlx
```

**Add option** makes the folder and opens it. To rename or remove an option, rename or
delete its folder. An option without files is not included.

An option can replace a file of the mod. If two options change the same file and both are
on, the last one in the order of their names is used. In Kingdom Hearts III and 0.2 the
`.pak` files replace nothing, and the ones of the options load after the ones of the mod.

A mod can have only options, and then it changes nothing until the player turns one on.

## A file or a folder

A `.khmod` is one file, ready to share and to install.

The folder is for authors who publish their mods in a repository, or who want to change
the recipe by hand. It has the files of the mod, with the same paths as in the game, the
icon and a `mod.yml` that copies each file. The options stay in `options`, and in the
`mod.yml` each one is a preference that can be `Disabled` or `Enabled`. To share it:

- upload its contents to a public repository, and install the mod with the address of the
  repository; or
- compress it as a `.zip`, which can be installed too.

It is a new folder with the name of the mod, and it never replaces one that is already
there. A `mod.yml` does not have a version: each change in the repository is a new one.

## What is checked

- Notes, projects of other programs, empty files and names that the game cannot have
  stay out of the mod.
- In the HD collections and Melody of Memory, the files are compared with the installed game. The capital
  letters are corrected, and the page lists the files that the game does not have:
  they can be new, or have a wrong name. The ones that are the same as in the game stay
  out of the mod. In the HD collections, new files need Panacea, and the application asks the
  player before installing it.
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
  for each file.
- The icon must be smaller than 2 MB and 2 million pixels.
