# Moogle Workshop

**English** · [Español](docs/readme/README.es.md) · [Deutsch](docs/readme/README.de.md) ·
[Français](docs/readme/README.fr.md) · [Italiano](docs/readme/README.it.md) ·
[Português](docs/readme/README.pt.md) · [日本語](docs/readme/README.ja.md)

A mod manager for the PC versions of Kingdom Hearts. Add mods, group them in
profiles, pick one and press **Play**. The game files are put back when you play
without mods.

This is a community project. It is not affiliated with or endorsed by Square Enix
or Disney.

![Library with one card for each game](docs/screenshots/library.png)

> [!WARNING]
> The project is still experimental. Back up your saves, and expect some mods not
> to work yet. If a mod needs something that is not supported, the game is not
> changed and the application says why.

## What it does

- Finds your games in Steam and Epic, or in a folder that you choose.
- Opens the pages of each game in Nexus Mods from the catalog.
- Adds mods from the catalog, a GitHub link, a `.khmod`, `.zip` or `.pak` file, or
  a KHPCPatchManager patch.
- Tells you when a mod has a new version, and updates it in all its profiles. It only
  downloads the files that change.
- Reads mods with a `mod.yml`. No other mod manager has to be installed.
- Extracts the files of a game and [makes a mod](#make-a-mod) with the ones that you change.
- Installs and updates the [tools](#tools-to-make-mods) that the community makes.
- Keeps several profiles for each game, with the order and the options of each mod. If two
  mods change the same file, the one higher up wins, and the profile tells you.
- Prepares the game when you press Play, and only changes what is needed.
- Makes a copy of every file before changing it. If something fails, it goes back.
- Asks before a mod runs its own code (Lua scripts or DLL files), and asks again if
  that code changes.
- Works with mouse, keyboard or controller, in seven languages and with fourteen
  themes. You can also use your own picture.

![Profiles with their mods, and a note when two of them change the same files](docs/screenshots/profiles.png)

## Games

| Game | Mods |
|---|---|
| Kingdom Hearts Final Mix | Game files, `mod.yml` recipes, Lua and DLL |
| Re:Chain of Memories | Game files, Lua and DLL |
| Kingdom Hearts II Final Mix | Game files, `mod.yml` recipes, Lua and DLL |
| Birth by Sleep Final Mix | Game files, ARC archives, Lua and DLL |
| Dream Drop Distance HD | Game files, Lua and DLL |
| 0.2 Birth by Sleep | `.pak` files |
| Kingdom Hearts III + Re Mind | `.pak` files |
| Melody of Memory | Only starts the game; its mods have their own installer |
| 358/2 Days, PC port | Mod folders and `.days` files |
| coded, PC port | Mod folders |
| 358/2 Days | `.days` files, with [KHMelonMix](docs/khmelonmix-integration.md) and your own ROM |
| Re:coded | Only starts the game, with KHMelonMix and your own ROM |

See [what works in each game](docs/compatibility-matrix.md) for the details.

## Install

**Windows 10 or 11 (64-bit).** The application is a single `.exe`: copy it to a folder
of its own and open it. Keep its name, because updates look for it. There is also an
installer. It uses Microsoft WebView2, which comes with Windows 11 and with updated
versions of Windows 10.

**Linux and Steam Deck.** The application is an `.AppImage`: allow it to run as a
program and open it. This part is new and has not been tried on a real Steam Deck yet.

- It opens the games of Steam, also when Steam comes from Flatpak, and the games of Epic
  that you installed with [Heroic](https://heroicgameslauncher.com/). Each game uses the
  Proton or Wine version that you chose there.
- Open each collection once from Steam or Heroic before using mods. To play the games of
  Steam, keep Steam open.
- KHMelonMix works in a folder of its own. The PC ports only exist for Windows.

**macOS.** Only the DS versions of 358/2 Days, with mods, and Re:coded can be played, with
KHMelonMix.

Your mods are kept in the folder of your user. **Settings › Mods folder** moves them to
another disk. If a game is installed twice, each profile can choose its installation.

Published versions look for a new one when they open, and update themselves when you
press the button of the notice.

## Make a mod

**Create mods** turns the files that you change into a mod. The models, the pictures and the
sounds are edited with the programs that you prefer.

1. Choose the game and press **Extract game**. Its files are saved in the folder that you
   choose, and the game is not changed.
2. Change the files that you want in that folder.
3. Press **Find my changes**. Only the files that you changed go into the mod.
4. Add options if you want, such as another colour or other voices. Each player turns them
   on or off.
5. Write the name, the author and the version, and choose an icon.
6. Save it as a `.khmod` file to share it, or as a folder with a `mod.yml` for your
   repository. You can also add it to your library to try it.

![Making a mod with the files of a game](docs/screenshots/create.png)

Each game of the HD collections takes from 2 to 9 GB once it is extracted, or from 14 to 54 GB
with the HD pictures and sounds. Kingdom Hearts III, 0.2 and the PC ports do not need it:
choose the folder with your files.

[Making a mod](docs/mod-creator.md) explains the folders, the options and the limits.

## Tools to make mods

**Tools** shows the programs that the community publishes on GitHub: viewers, editors,
converters… You can filter them by game, and see only the ones that you have installed.

- If its author prepared it, a tool is installed, opened, updated and uninstalled from the
  application. If not, there is a link to its page.
- Each tool stays in a folder of its own. Nothing is changed in the games.
  **Settings › Tools folder** moves them to another disk.
- Nobody reviews these programs, so the application asks before installing one. Install only
  the ones that you trust.

![Tools of the community, one of them installed](docs/screenshots/tools.png)

### Show your tool

Add the topic `moogle-workshop-tool` to your GitHub repository, and the one of each game that
it works with. They are the same as [the ones of the mods](#show-your-mod-in-the-catalog).

To let players install it, add a `tool.yml` to the main folder:

```yaml
title: BBS Model Editor
description: Opens and changes the models of Birth by Sleep.
windows:
  download: BbsEditor-*.zip
  open: BbsEditor.exe
```

`download` is the name of a file in your last release, with `*` in the part that changes.
`open` is the program inside the ZIP. An `icon.png` in the main folder is its picture.
[Tools to make mods](docs/tools.md) explains everything else.

## Show your mod in the catalog

Add two topics to your GitHub repository: `moogle-workshop` and the one of the
game. If it works in several games, add the topic of each one.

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
| `khrecoded` | Re:coded |
| `khml` | Missing-Link |

With a `mod.yml` in the main folder, players can add the mod from the application.
Without it, the catalog links to your page. The mods of the PC ports do not need it:
the folders are enough, as [their page](docs/ports-adapter.md) explains.

![Themes and languages in Settings](docs/screenshots/settings.png)

The captures use example mods. The pictures of the themes come with the application
and belong to their owners, Square Enix and Disney.

## Build it

You need Rust 1.98.0, Node.js 24.20.0 and pnpm 11.24.0.

```sh
corepack enable
corepack prepare pnpm@11.24.0 --activate
pnpm --dir apps/desktop install --frozen-lockfile
pnpm --dir apps/desktop tauri build --no-bundle
```

The result is `target/release/moogle-workshop-desktop.exe`. To work on the
interface with live reload, use `pnpm --dir apps/desktop tauri:dev`.

Before sending a change:

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo test --workspace --all-features
pnpm --dir apps/desktop build
pnpm --dir apps/desktop test
```

GitHub runs the same checks on Windows, Linux and macOS. A push to `main` that
passes them also publishes a version; see
[releases and updates](docs/release-and-updates.md).

## How the code is organised

| Folder | Content |
|---|---|
| `crates/` | The logic, in small Rust libraries: formats, games, profiles, stores and installation |
| `apps/desktop/src/` | The interface, with one folder for each part of the application |
| `apps/desktop/src-tauri/` | The native side of the application |
| `apps/cli/` | A command-line tool for checks |
| `docs/` | How each part works |

Start with the [architecture](docs/architecture.md). The
[index of the documentation](docs/README.md) has every page. The most useful ones:

- [How Play prepares a profile](docs/profile-play-workflow.md)
- [How files are installed and restored](docs/filesystem-transactions.md)
- [Where mods can come from](docs/external-mod-sources.md)
- [Compatibility with `mod.yml`](docs/legacy-repository-compat.md)
- [The `.khmod` format](docs/khmod-format.md)
- [Lua scripts and DLL files](docs/lua-backend-integration.md)
- [Controller](docs/controller-navigation.md) and [languages](docs/localization.md)

The code is written from public documentation and from how files behave. Code from
other mod managers is not copied; see the [clean-room policy](docs/clean-room-policy.md).

AI-assisted coding tools were used to help make this possible.
