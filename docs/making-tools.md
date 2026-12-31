# How to publish a tool

**Tools** is a page of the application for the programs that help to make mods: editors, converters,
viewers… You publish yours on GitHub, as always. This guide says how to get it listed there, and how to let
players install it and update it with one click.

- [Step by step](#step-by-step)
- [What goes in the tool.yml](#what-goes-in-the-toolyml)
- [Examples](#examples)
- [New versions](#new-versions)
- [If something does not work](#if-something-does-not-work)

## Step by step

![Tools, with the ones that can be installed](screenshots/tools.png)

1. In the page of your repository, press the gear next to *About* and add these topics:
   `moogle-workshop-tool`, and the one of each game that your tool works with, such as `kh2` or `bbs`.
   [Here is the list](publishing.md#topics-of-the-games).
2. Add an `icon.png` to the main folder. It is the picture of the tool.
3. Publish your program in a release: open **Releases**, press **Draft a new release** and drop the file
   there. The best is a `.zip` with the program and what it needs.
4. Add a `tool.yml` to the main folder of the repository:

   ```yaml
   title: BBS Model Editor
   description: Opens and changes the models of Birth by Sleep.
   windows:
     download: BbsEditor-*.zip
     open: BbsEditor.exe
   ```

5. In the application, open **Tools** and press **Search again**. It can take some minutes to appear.

The first step is enough to be in the list, with a link to your page. The others are for players to install
the tool from there.

## What goes in the tool.yml

| Field | What it is |
|---|---|
| `title` | The name of the tool. Without it, the name of the repository is used. |
| `description` | One or two sentences. Without it, the description of the repository is used. |
| `windows`, `linux` | What to download in each system. Write only the ones that you have. |
| `download` | The name of a file in your last release. Put `*` in the part that changes, such as the version. Only one file can match. GitHub changes the spaces of the names to dots: both ways work. |
| `open` | The program inside the ZIP, for example `bin/BbsEditor.exe`. |

- `download` can be a `.zip`, an `.exe` in Windows, or an `.AppImage` in Linux. An installer does not work
  well here: use a ZIP with the program.
- `open` is not needed when the main folder of the ZIP has only one `.exe` or `.AppImage`. If there are
  several, or none, the tool is installed and its folder can be opened.
- If everything in the ZIP is inside one folder, that folder is skipped. `open` can have it or not.
- There is nothing for macOS yet. There, the tools only link to their page.

## Examples

The release has the program directly, without a ZIP. Then `open` is not needed:

```yaml
title: KH1 ARD Viewer
windows:
  download: KH1 ARD Viewer.exe
```

A tool for Windows and Linux, with the version in the names of the files:

```yaml
title: BBS Model Editor
description: Opens and changes the models of Birth by Sleep.
windows:
  download: BbsEditor-*-win.zip
  open: BbsEditor.exe
linux:
  download: BbsEditor-*.AppImage
```

The program is in a folder of the ZIP:

```yaml
title: Texture Converter
windows:
  download: TextureConverter.zip
  open: bin/converter.exe
```

## New versions

Publish another release with the same names of files. There is no need to change the `tool.yml`: the version
is the tag of the last release, and the players get a notice. Drafts and pre-releases do not count.

An update keeps the files that the tool or the player made in its folder, and the settings that were changed
(`.ini`, `.json`, `.cfg`…). Everything else is the new version.

## If something does not work

| What happens | What to look at |
|---|---|
| The tool is not in the list | The topics: `moogle-workshop-tool` and at least one of a game. The repository has to be public. |
| It only has a link to its page | The `tool.yml` is not in the main folder, or it has nothing for that system. |
| “Its tool.yml has an error” | Almost always the spaces at the start of a line, or a text with `:` that needs quotes. |
| The file is not found | The name in `download` is not the one of the release, or two files match it. |
| The tool is installed, but only its folder opens | There are several programs in the ZIP. Write the right one in `open`. |
| Windows warns about the program | It does it with programs that few people have downloaded. Say it in your page. |

Your tool is yours: add a `LICENSE` file to say what others can do with it. What the application does to
install it is in [How Tools works](tools.md).
