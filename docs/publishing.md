# Show your mods and tools

The catalog and **Tools** show repositories of GitHub that have some topics. To add them, open the
page of your repository and press the gear next to *About*.

| What you made | Topics |
|---|---|
| A mod | `moogle-workshop` and the one of its game |
| A tool | `moogle-workshop-tool` and the one of each game that it works with |

If a mod works in several games, add the topic of each one. A new repository can take some minutes to
appear.

## Topics of the games

| Topic | Game |
|---|---|
| `kh1` | Kingdom Hearts Final Mix |
| `recom` | Re:Chain of Memories |
| `kh2` | Kingdom Hearts II Final Mix |
| `bbs` | Birth by Sleep Final Mix |
| `kh3d` | Dream Drop Distance HD |
| `kh02` | 0.2 Birth by Sleep |
| `kh3` | Kingdom Hearts III |
| `khmom` | Melody of Memory |
| `khdays` | 358/2 Days, PC port and DS |
| `khcoded` | coded, PC port |
| `khrecoded` | Re:coded, DS |
| `khml` | Missing-Link |

## Mods

- With a `mod.yml` in the main folder, players can add the mod from the application. The easiest way
  to get one is **Create mods**; see [How to make a mod](making-mods.md).
- Without it, the catalog links to your page.
- The mods of the PC ports do not need it: the folders are enough, as
  [their page](ports-adapter.md) explains.
- Files of more than 100 MB go in a release, and the `mod.yml` names them. See
  [Large files](making-mods.md#large-files).
- A mod can have [parts that the player chooses](making-mods.md#several-files-and-parts-to-choose), and it
  can [need another mod](making-mods.md#using-another-mod).
- An `icon.png` in the main folder is the picture of the mod.

### An install button in your page

Put a link to `moogle-workshop://add/Owner/Name`, with the name of your repository. It opens the
application with your mod, and the player decides whether to add it. GitHub does not allow these
links in a README, so use it in your own page.

## Tools

The topics are enough to be in the list, with a link to your page. An `icon.png` in the main folder is
the picture of the tool.

To let players install it, add a `tool.yml` to the main folder:

```yaml
title: BBS Model Editor
description: Opens and changes the models of Birth by Sleep.
windows:
  download: BbsEditor-*.zip
  open: BbsEditor.exe
```

`download` is the name of a file in your last release, with `*` in the part that changes. `open` is the
program inside the ZIP. [How to publish a tool](making-tools.md) explains
everything else, with more examples.

## Your work is yours

Being in the application gives us no rights over your mod or your tool. Add a `LICENSE` file to your
repository to say what others can do with it, such as sharing it or using parts of it. Without one,
they have to ask you.
