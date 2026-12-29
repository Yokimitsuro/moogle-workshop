# Making a mod

**Add mods › Create mod** turns a folder into a `.khmod` file. It is optional, and
it does not edit models or textures: the files are made with other programs.

1. Choose the game and the folder with your files.
2. Read what the page says about them.
3. Write the name, the author and the version, and choose an icon if you want.
4. Save the `.khmod`, or add the mod to your library to try it in a profile.

The folder and the game are only read.

## How the folder must be

| Game | Folder |
|---|---|
| HD collections | Each file in the same folder as in the game, such as `obj/P_EX100.mdlx`. The HD parts go in `remastered/<file>/`. |
| Kingdom Hearts III and 0.2 | The `.pak` files. They load in the order of their paths. |
| 358/2 Days, PC port | The folder that you would put in `mods`. The name and the author come from its `mod.ini`. |
| coded, PC port | The folder with `data`, `fonts`, `hd`, `lang` or `sd` inside. |

Other folders around these ones do not matter, and `original` and `remastered` can
also be inside one such as `kh2_first`. A loose `.lua` file goes to `scripts`.

An `icon.png`, `icon.jpg` or `icon.webp` next to the files is used as the icon.

## What is checked

- Notes, projects of other programs, empty files and names that the game cannot have
  stay out of the mod.
- In the HD collections, the files are compared with the installed game. The capital
  letters are corrected, and the page lists the files that the game does not have:
  they can be new, or have a wrong name. New files need Panacea, and the application
  asks the player before installing it.
- If two files go to the same place, only the first one is used.
- Scripts and DLL files are allowed, but the player has to accept them before playing.

## New versions

The identifier of the mod comes from its name, its author and its game. Keep the three
and raise the version, and the profiles will know that it is the same mod.

## Limits

- A mod is for one game and replaces whole files. It has no options.
- 49,900 files and 16 GB for each mod. In the HD collections and the PC ports, 512 MB
  for each file.
- The icon must be smaller than 2 MB and 2 million pixels.
