# How to make a mod

A mod changes files of a game: models, textures, music, voices, texts, statistics… This guide goes
from your first mod to the ones that are written by hand. You need the game, Moogle Workshop, and the
programs that you use to edit each kind of file. In **Tools** there are some made by the community.

- [Your first mod](#your-first-mod)
- [Where the files go](#where-the-files-go)
- [Options](#options)
- [A file or a folder](#a-file-or-a-folder)
- [Writing the mod.yml by hand](#writing-the-modyml-by-hand)
- [Large files](#large-files)
- [Lua scripts and DLL files](#lua-scripts-and-dll-files)
- [Trying it, sharing it and updating it](#trying-it-sharing-it-and-updating-it)
- [If something does not work](#if-something-does-not-work)

## Your first mod

As an example, this mod changes the clothes of Sora in Kingdom Hearts II.

![Create mods, with the changes that were found](screenshots/create.png)

1. Open **Create mods** and choose **KH II**.
2. Press **Extract game** and choose a folder. The textures are HD pictures, so turn on
   **Include the HD images and sounds**. The game itself is not touched.
3. Press **Open folder** and go to `remastered/obj/P_EX100.mdlx`. The `.dds` files are the textures of
   Sora. Edit one and save it with the same name, the same size and the same format.
4. Go back and press **Find my changes**. The page lists the files that are different from the game.
   Only those go into the mod.
5. Write its name, your name and the version. An icon is optional.
6. Press **Add to my library**, add the mod to a profile and play.
7. When you like it, press **Save .khmod** to get the file that you can share.

If you already have your files, choose **I already have my files** instead of extracting the game.
Put each one in the same folder as in the game.

### How much space it needs

| Game | Original files | With HD pictures and sounds |
|---|---:|---:|
| KH Final Mix | 4 GB | 24 GB |
| Re:Chain of Memories | 2 GB | 14 GB |
| KH II Final Mix | 9 GB | 46 GB |
| Birth by Sleep Final Mix | 3 GB | 20 GB |
| Dream Drop Distance HD | 3 GB | 54 GB |
| Melody of Memory | 8 GB | |

If you stop, extract to the same folder again and it goes on from there. Your changes are never
replaced. To get an original file back, delete yours and extract again.

The PC ports of 358/2 Days and coded do not need this step, because their files are not packed.

### Encrypted games

The files of 0.2, Kingdom Hearts III and Melody of Memory are encrypted. To extract them you have to
write the key of the game. The application does not include it and does not save it.

- 0.2 and Kingdom Hearts III use an AES key of 32 bytes, in hexadecimal or in Base64. It is the same in
  Steam and in Epic.
- Melody of Memory uses a text. You can write it as it is, or in hexadecimal. It is also needed to
  save the mod, because the game only reads those files encrypted.

Without the key, you can still make a mod from files that you already have.

## Where the files go

The folder of the mod has the same folders as the game.

| Game | What the folder has | For example |
|---|---|---|
| KH Final Mix | The files of the game | `xa_ex_0010.mdls` |
| Re:Chain of Memories | The files of the game | `CARD/0001/CA0001.RTM` |
| KH II Final Mix | The files of the game | `obj/P_EX100.mdlx` |
| Birth by Sleep Final Mix | The files of the game | `arc/pc/p01base.arc` |
| Dream Drop Distance HD | The files of the game | `chara/pc/p_tl01/mig/0/bin/p_tl010.pmo` |
| 0.2 and Kingdom Hearts III | `.pak` files, or loose files that go in a new `.pak` | `KINGDOM HEARTS III/Content/…` |
| Melody of Memory | `AssetBundles`, `Data`, `Japan`, `Sead` or `World` | `Sead/…` |
| 358/2 Days, PC port | The folder that you would put in `mods` | `mod.ini` |
| coded, PC port | `data`, `fonts`, `hd`, `lang` or `sd` | `hd/…` |

- In the first five games, the HD pictures and sounds go in `remastered`, in a folder with the name of
  their file: `remastered/obj/P_EX100.mdlx/-0.dds`.
- Capital letters do not matter, and neither do other folders around these ones, such as
  `original` or `kh2_first`.
- The videos of those five games go in [their own folder](#the-videos-of-the-hd-games).
- In 0.2 and Kingdom Hearts III, Unreal keeps each thing in several files, such as `.uasset` and
  `.uexp`. Keep them together.
- An `icon.png` in the main folder is the icon of the mod.

### The videos of the HD games

They are `.mp4` files outside the packages of the game, so **Extract game** does not have them. You can
see the original ones in the folder of the game, inside `STEAM` or `EPIC`. In the mod, use one of these
folders:

| Game | Folder of its videos |
|---|---|
| KH Final Mix | `KH1Movie` |
| Re:Chain of Memories | `KHCReSource/BIN/movie` |
| KH II Final Mix | `KH2ReSource/zmovie/en` |
| Birth by Sleep Final Mix | `BBSReSource/movie/EN` |
| Dream Drop Distance HD | `KH3D_ReSource/movie/dt` |

For example, `KH1Movie/OPN.mp4` is the opening of the first game. Your video takes the place of the one
of the game, whichever store it comes from. The original one is kept, and comes back when the mod is
taken out.

## Options

An option is a part of the mod that each player turns on or off in a profile, such as another colour or
other voices. They are off at the start.

Each option is a folder inside `options`, with its files in the same places as the ones of the mod:

```text
obj/P_EX100.mdlx
options/Blue suit/obj/P_EX100.mdlx
options/Blue Keyblade/obj/W_EX010.mdlx
```

**Add option** makes the folder and opens it. To rename an option, rename its folder. **Remove** takes it
out of the mod, and keeps its files in another folder in case you want them back.

- An option can replace a file of the mod.
- If two options change the same file and both are on, the last one in the list is used.
- A mod can have only options. It changes nothing until the player turns one on.

If the player must choose only one of several, such as the colour of the clothes, write the same **Group**
in all of them. Then they can turn on one of the group, or none.

### Using another mod

If your mod does not work without another one that is on GitHub, write its address in **Other mods it
needs**. A player who does not have it is asked whether to add it too. With a yes, both are added and go to
the same profile. With a no, a message says that yours does not work without it, and nothing is added.

## A file or a folder

| | `.khmod` | Folder with `mod.yml` |
|---|---|---|
| Best for | Sharing one file | Publishing in GitHub, and changing the mod by hand |
| How it is added | With the file | With the address of the repository, or as a `.zip` |
| Updates | The player adds the new file | The application finds them alone |

Both come from the same page, and a mod can have both. The folder has your files, the icon and a
`mod.yml` that says where each one goes.

When the files are too large for GitHub, the folder has two others inside:

- `repository`, with the `mod.yml` and the icon. Upload what is in it to your repository.
- `release`, with your files in ZIP files. Add all of them to a [release](#large-files) of that repository,
  without renaming them.

## Writing the mod.yml by hand

A `mod.yml` can do something that a folder of files cannot: change only a part of a file. Two mods that
replace the same file cannot work together, because the one that is higher in the profile wins. Two mods
that change different values of the same table can.

This is the smallest one:

```yaml
title: Halloween Sora
originalAuthor: Your name
description: Sora wears his Halloween Town clothes everywhere.
game: kh2
assets:
- name: obj/P_EX100.mdlx
  method: copy
  source:
  - name: obj/P_EX100.mdlx
```

| Field | What it is |
|---|---|
| `title`, `originalAuthor`, `description` | What the player sees |
| `game` | `kh1`, `recom`, `kh2`, `bbs`, `kh3d`, `kh02`, `kh3`, `khmom`, `khdays` or `khcoded` |
| `logo` | The icon. Without it, `icon.png` is used |
| `download` | The large files, which are in a [release](#large-files) |
| `assets` | The changes, in order |
| `name`, in a change | The file of the game |
| `method` | What to do with it. `copy` puts your file there |
| `source` | Your file, with its path inside the mod. It can be in any folder |

Write the paths with `/`, and mind the spaces at the start of each line: they are part of the format.

### The same file in several places

This one also puts the Keyblade in Halloween Town and in Space Paranoids, which have their own:

```yaml
title: One Keyblade for all
originalAuthor: Your name
game: kh2
assets:
- name: obj/W_EX010.mdlx
  multi:
  - name: obj/W_EX010_NM.mdlx
  - name: obj/W_EX010_TR.mdlx
  method: copy
  source:
  - name: keyblade.mdlx
```

### Changing some values of a table

In Kingdom Hearts II, many files are archives with other files inside. `binarc` opens the archive and
changes only the entries that you name. `listpatch` changes only the values that you write.

This mod gives Sora more strength at level 99, and puts the Oathkeeper in a chest of the Land of
Dragons:

```yaml
title: A better journey
originalAuthor: Your name
game: kh2
assets:
- name: 00battle.bin
  method: binarc
  source:
  - name: lvup
    type: List
    method: listpatch
    source:
    - name: levels.yml
      type: lvup
- name: 03system.bin
  method: binarc
  source:
  - name: trsr
    type: List
    method: listpatch
    source:
    - name: chests.yml
      type: trsr
```

```yaml
# levels.yml
Sora:
  99:
    Strength: 80
```

```yaml
# chests.yml
21:
  ItemId: 42
```

There are more tables, such as items, shops, abilities, enemies, bonuses and synthesis. The
[formats](formats) have one page for each, with its fields.

### Changing texts

Each language has its own folder: `us` is English, `sp` Spanish, `fr` French, `gr` German and `it`
Italian.

```yaml
title: Bigger potions
originalAuthor: Your name
game: kh2
assets:
- name: msg/us/sys.bar
  method: binarc
  source:
  - name: sys
    type: List
    method: kh2msg
    source:
    - name: texts.yml
      language: en
- name: msg/sp/sys.bar
  method: binarc
  source:
  - name: sys
    type: List
    method: kh2msg
    source:
    - name: texts.yml
      language: sp
```

```yaml
# texts.yml
- id: 0x2f8
  en: Big Potion
  sp: Poción grande
```

### Options in a mod.yml

They are called preferences. Each change says which value turns it on. The one in `value` is used at the
start, and the application offers the others when the mod is added.

```yaml
title: Colours for Halloween
originalAuthor: Your name
game: kh2
preferences:
- title: Colour of the clothes
  key: colour
  type: options
  options: [Red, Blue, Black]
  value: Red
assets:
- name: obj/P_EX100_NM.mdlx
  method: copy
  condition:
    key: colour
    value: Red
  source:
  - name: red.mdlx
- name: obj/P_EX100_NM.mdlx
  method: copy
  condition:
    key: colour
    value: Blue
  source:
  - name: blue.mdlx
- name: obj/P_EX100_NM.mdlx
  method: copy
  condition:
    key: colour
    value: Black
  source:
  - name: black.mdlx
```

Only one value is used at a time. Here the player chooses blue, black, or none of them to keep the red.

### Another mod in a mod.yml

The mods that yours needs go in `dependencies`. See [using another mod](#using-another-mod).

```yaml
title: More rooms
originalAuthor: Your name
game: kh2
dependencies:
- name: author/other-mod
assets:
- name: obj/P_EX100.mdlx
  method: copy
  source:
  - name: model.mdlx
```

[Compatibility with `mod.yml`](legacy-repository-compat.md) lists every method and field.

## Large files

GitHub does not accept files over 100 MB in a repository, but a release can have files of up to 2 GB
each. Put them there and write their names in `download`. The player only presses **Add**: the
application downloads them and puts each one in its place.

**Create mods** prepares all of this when a mod needs it. You only have to
[upload its two folders](#a-file-or-a-folder).

If your files are already in a release, choose **They are already in a Release** and paste its address. It is
there for 0.2, Kingdom Hearts III, Melody of Memory and the PC ports. Say which files are always used, which
ones are optional and which ones have nothing to do with the mod, such as an installer. The page shows how
the players will see them, and makes the `mod.yml` for your repository.

To do it by hand:

1. In your repository, open **Releases** and press **Draft a new release**.
2. Drop your files there and publish it.
3. Add a `mod.yml` to the main folder of the repository.

In 0.2 and Kingdom Hearts III, the file is a `.pak`:

```yaml
title: Spanish voices
originalAuthor: Your name
game: kh3
download: SpanishVoices.pak
```

In the PC ports and in Melody of Memory, it is a `.zip` with the folders that you would put in the game.
See [where the files go](#where-the-files-go).

```yaml
title: Another Roxas
originalAuthor: Your name
game: khdays
download: AnotherRoxas.zip
```

Those games need nothing else, because the files already say where they go. In 0.2 and Kingdom Hearts III,
a `.zip` can also have several `.pak` files and the videos of `CriMovie` and `Movies`, in those folders.

### Several files, and parts to choose

`download` can also be a list. The files with an `option` are a part that the player can leave out. Each
different name is one part, and without a name they are always used:

```yaml
title: Voices in Spanish
originalAuthor: Your name
game: kh0.2
download:
- Voices-*.zip
- file: OpeningSong.zip
  option: Opening song
- file: EndingSong.zip
  option: Ending song
```

When somebody adds this mod, the application shows both songs with their size. The player marks the two of
them, only one or none. Only the marked ones are downloaded, and they are on from the start. The new
versions of the mod keep the same choice.

- `*` is any text, such as the version or the number of a part.
- To split a mod of more than 2 GB, make several normal ZIP files, each one with some of the files. The
  volumes that other programs make, such as `.z01` or `.part1.rar`, cannot be read.

### Only one of several parts

The parts with the same `group` exclude each other: the player chooses one of them, or none.

```yaml
title: Voices in Spanish
originalAuthor: Your name
game: kh0.2
download:
- Voices-*.zip
- file: OpeningSpanish.zip
  option: In Spanish
  group: Opening song
- file: OpeningJapanese.zip
  option: In Japanese
  group: Opening song
- file: EndingSong.zip
  option: Ending song
```

Here the player chooses the language of the opening song, and whether to have the ending song. The parts of
a group can have the same files, because only one is used.

### In the other games

The five games of the HD collections also need the changes in `assets`. The files of a `.zip` are named as
if they were in the repository:

```yaml
title: Halloween Sora in HD
originalAuthor: Your name
game: kh2
download: HalloweenSora.zip
assets:
- name: obj/P_EX100.mdlx
  method: copy
  source:
  - name: obj/P_EX100.mdlx
```

The [videos](#the-videos-of-the-hd-games) are the exception: their folder already says where they go, so
they do not need to be in `assets`. Here the voices are in the repository, and the videos in a release:

```yaml
title: Voices in Spanish
originalAuthor: Your name
game: kh1
download:
- file: VideosSpanish.zip
  option: With the songs in Spanish
  group: Videos in Spanish
- file: VideosEnglish.zip
  option: With the songs in English
  group: Videos in Spanish
assets:
- name: remastered/voice.bin/line1.scd
  method: copy
  source:
  - name: remastered/voice.bin/line1.scd
```

Each ZIP has its own `KH1Movie` folder. A mod that is only videos does not need `assets` at all.

### New versions

Publish another release each time that the files change. The players who have the mod get a notice, and
only the files that are different are downloaded.

If a download is cut off, it goes on from there. After closing the application, the files that were
complete are kept. One huge file inside a `.zip` starts again, so upload a large `.pak` as it is.

## Lua scripts and DLL files

They work in the five games of the HD collections. In a folder of files, a `.lua` goes in `scripts`, and a
plugin in `dll`. In a `mod.yml` they are copied like any other file:

```yaml
title: Faster Sora
originalAuthor: Your name
game: kh2
assets:
- name: scripts/faster-sora.lua
  method: copy
  source:
  - name: faster-sora.lua
```

- The modules that a script loads with `require` go in `scripts/io_packages`, and so do the `.txt`
  and `.json` files that it reads from there.
- What a plugin reads, such as pictures, sounds or its `.ini`, goes in `dll` too, also in folders. If the
  plugin changes its `.ini` while the game is open, the change stays until the player changes the mods.
- They are programs, so the player has to accept them before playing. Say in your page what they do.

## Trying it, sharing it and updating it

- **Try it** in a profile that only has your mod. Then add others, to see that they get along.
- **To share it**, [publishing](publishing.md) says how to get it listed in the application, and why it
  should have a license.
- **Only share what you made.** Do not upload files of the game that you did not change.
- **A new version of a `.khmod`** keeps the same name, author and game, with a higher version number.
- **A new version of a repository** needs nothing else: each change that you upload is one, and the
  players get a notice.

## If something does not work

| What happens | What to look at |
|---|---|
| “You have not changed any file yet” | The file was saved in another folder, or with another name. |
| “The game does not have these files” | The name or the folder is not the one of the game. If the file is new, it is fine. |
| The mod is on, but the game looks the same | In the HD games, the picture that is seen is the one in `remastered`. Also check that no mod above yours changes the same file. |
| The texture has strange colours | The `.dds` was saved with another format or size. |
| The `mod.yml` cannot be read | Almost always the spaces at the start of a line, or a text with `:` that needs quotes. |
| Some files of a mod from a repository are missing | They were not uploaded, or the `mod.yml` has another name for them. |

How the page finds the changes, and its limits, are in [How Create mods works](mod-creator.md).
