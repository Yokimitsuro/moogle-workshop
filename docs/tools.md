# Tools to make mods

Tools is a page of the application, like the catalog, for the programs that help to make mods:
editors, converters, viewers… Their authors publish them on GitHub. Moogle Workshop shows
them, and can install, open, update and uninstall them.

## Show your tool

[Show your mods and tools](publishing.md) says which topics the repository needs. They are enough to
be in the list, with a link to its page.

## Let players install it

Add a `tool.yml` to the main folder of the repository:

```yaml
title: BBS Model Editor
description: Opens and changes the models of Birth by Sleep.
windows:
  download: BbsEditor-*-win.zip
  open: BbsEditor.exe
linux:
  download: BbsEditor-*.AppImage
```

| Field | What it is |
|---|---|
| `title` | The name of the tool. Without it, the name of the repository is used. |
| `description` | One or two sentences. Without it, the description of the repository is used. |
| `windows`, `linux` | What to download in each system. Write only the ones that you have. |
| `download` | The name of a file in your last release. Put `*` in the part that changes, such as the version. Only one file can match. GitHub changes the spaces of the names to dots: both ways work. |
| `open` | The program inside the ZIP, for example `bin/BbsEditor.exe`. |

- `download` can be a `.zip`, an `.exe` in Windows, or an `.AppImage` in Linux. An installer
  does not work well here: use a ZIP with the program.
- `open` is not needed when the main folder of the ZIP has only one `.exe` or `.AppImage`. If
  there are several, or none, the tool is installed and its folder can be opened.
- If everything in the ZIP is inside one folder, that folder is skipped. `open` can have it
  or not.
- The version is the tag of the last release. Drafts and pre-releases do not count.
- To publish a new version, make a release with the same names of files. There is no need to
  change `tool.yml`.

There is nothing for macOS yet. There, the tools only link to their page.

## What happens when a tool is installed

1. The player is asked once, because it is a program that nobody has reviewed.
2. The `tool.yml` and the last release are read, and the file is downloaded from the releases
   of that repository. No other address is accepted. When GitHub gives its SHA-256, it must be
   the same. The limit is 2 GiB.
3. The ZIP is unpacked in a new folder. It is refused if a file wants to go out of it, or if it
   has links or repeated names.
4. The folder takes its place in `tools/`, with the data of the application. Nothing is
   installed in Windows, in the games or in other folders.

This happens in a separate process, as with the mods. Cancelling it leaves nothing behind, and
an interrupted change is finished the next time.

**Settings › Tools folder** moves the tools to another folder, for example in another disk. They
go to `tools/` inside the chosen one, with the files that they made. They must be closed, and if
something fails nothing changes. The choice is in `tools-folder.json`, next to the data of the
application. If that disk is not connected, the application says so instead of using another
folder.

Nothing is opened until the player presses Open. In Windows the program is marked as
downloaded, as a browser does, so Windows can warn about it the first time.

## The list

The favorites are first, then the installed ones, and then the others. The buttons at the top show
only the favorites, the installed ones or the ones that are not installed. The heart of each tool marks it as a favorite, also
before installing it.

## New versions

The application asks for the last version of the installed tools when it starts, and when Tools
is opened. Updating needs a click.

An update keeps the files that the tool or the player made in its folder, and the settings that
were changed (`.ini`, `.json`, `.cfg`…). Everything else is the new version. A tool must be
closed to update or uninstall it. Uninstalling deletes its folder, with what was saved inside.

## Code

`crates/modding-tools` reads `tool.yml` and the release, unpacks, and keeps the folder of the
tools. `apps/desktop/src-tauri/src/tools` searches, downloads and opens. The search and the
pictures are shared with the catalog, in `github`.
