# Moogle Workshop

**English** · [Español](docs/readme/README.es.md) · [Deutsch](docs/readme/README.de.md) ·
[Français](docs/readme/README.fr.md) · [Italiano](docs/readme/README.it.md) ·
[Português](docs/readme/README.pt.md) · [日本語](docs/readme/README.ja.md)

**The easy way to play Kingdom Hearts with mods on PC.** Add the mods you like, press **Play**,
and that's it. Want the original game back? Play without mods, and everything is as it was.

![Your library, with all the games](docs/screenshots/library.png)

> [!WARNING]
> Moogle Workshop is still in its first versions. Back up your saves, and don't be surprised if
> some mods don't work yet.

## Download

Get the [latest version](https://github.com/Yokimitsuro/moogle-workshop/releases/latest) for your
system:

| System | File |
|---|---|
| Windows 10 and 11 | `windows-setup.exe`, or `moogle-workshop-desktop.exe` if you'd rather not install anything |
| Linux and Steam Deck | `linux.AppImage` |
| macOS | `macos-arm64.dmg`, or `macos-x64.dmg` for a Mac with Intel |

From then on, the application tells you when there is a new version, and updates with one click.

- **Windows:** if a warning says that it doesn't recognise the application, press *More info* and
  *Run anyway*. If you use the `.exe` without the installer, keep it in a folder of its own and
  don't rename it.
- **Linux and Steam Deck:** allow the file to run as a program, and open it. It works with your
  Steam games, and with the Epic ones that you have in [Heroic](https://heroicgameslauncher.com/).
  Open each collection there at least once before using mods. It hasn't been tried on a real Steam
  Deck yet.
- **macOS:** it works with the Steam and Epic games that you have in
  [CrossOver](https://www.codeweavers.com/crossover), and with the Epic ones that you have in
  Heroic. Open each collection there at least once before using mods. It [hasn't been tried with
  the real games yet](docs/mac.md): if you try it, [tell us how it goes](https://github.com/Yokimitsuro/moogle-workshop/issues).

## How to use it

1. **Open it.** It finds your Steam and Epic games by itself. If one is missing, choose its folder
   in **Settings**.
2. **Add mods** from the catalog, with a GitHub link, or with a file that you downloaded.
3. **Create a profile** and put the mods that you want in it.
4. **Press Play.** Moogle Workshop gets the game ready and opens it.

## What else you can do

- **Have several profiles for each game**, each with its own mods, order and options.
- **Know when two mods clash.** The profile tells you, and the one higher up in the list wins.
- **Keep your mods up to date.** You'll know when there is a new version, and only what changed is
  downloaded.
- **Discover mods** in the catalog, which also takes you to the page of each game in Nexus Mods.
- **Use the mods you already have.** The ones with a `mod.yml` and the KHPCPatchManager patches
  work, and you don't need to install anything else.
- **Edit your saves**, and take them from one place to another: Steam, Epic,
  Microsoft Store, Switch, PS2, PS3, PS4, PSP, DS or GBA. It's new, and the saves of consoles
  [haven't been tried yet](docs/save-editor.md).
- **Make it yours.** Mouse, keyboard or controller, seven languages, and sixteen themes or your
  own background.

| Profiles | Themes |
|---|---|
| ![A profile that says that two of its mods clash](docs/screenshots/profiles.png) | ![Some of the themes, in Settings](docs/screenshots/settings.png) |
| **Create mods** | **Tools** |
| ![Making a mod from the files of a game](docs/screenshots/create.png) | ![Tools made by the community](docs/screenshots/tools.png) |

## Games

| Game | Mods |
|---|---|
| **HD 1.5+2.5:** Final Mix, Re:Chain of Memories, II Final Mix and Birth by Sleep | Yes |
| **HD 2.8:** Dream Drop Distance and 0.2 | Yes |
| **Kingdom Hearts III** and Re Mind | Yes |
| **358/2 Days** and **coded**, the PC ports | Yes, on Windows |
| **358/2 Days** and **Re:coded**, the DS games | Yes, with KHMelonMix and your own ROM |
| **Melody of Memory** | Yes |

KHMelonMix is an emulator. You can install it from **Settings**, and the 358/2 Days port too. ROMs
are never downloaded.

## Questions

**Can it break my game?**
It shouldn't: it saves a copy of each original file before changing it. To get them back, play
without mods, or press **Restore originals** in **Settings**.

**Are mods safe?**
Their authors publish them and nobody checks them first, so use the ones from people that you
trust. If a mod has its own code (scripts or DLL files), the application asks you before running
it.

**Where are my mods? Can I move them?**
In your user folder. If they take too much space, take them to another disk in **Settings › Mods
folder**. It's the same for the tools: **Settings › Tools folder**.

**I have the same game on Steam and on Epic. Which one is used?**
The one you want: each profile can use a different installation.

**Can I play with Archipelago?**
Yes, in Kingdom Hearts, Kingdom Hearts II and Birth by Sleep. Press **Add seed** and choose your file:
each seed gets its own profile and its own saves, with the mods it needs already in order. [Here is
how](docs/archipelago.md).

**Can I have separate saves for a mod?**
Yes. In **Profiles**, tick **Separate saves for this profile**: yours are not touched, and they come
back when you close the game. [More about it](docs/profile-saves.md).

**A mod doesn't work.**
Look first at [what works in each game](docs/compatibility-matrix.md). If it should work,
[tell us](https://github.com/Yokimitsuro/moogle-workshop/issues), and say which mod and which game
it is.

## Make your own mods

In **Create mods**, extract the files of a game, change what you want with your usual programs, and
press **Find my changes**. The application gathers what you changed and makes the mod, ready to
share.

The files of KH III, 0.2 and Melody of Memory are encrypted. To extract them you need the key of the
game, which the application does not include. If you already have your files, you can use them
directly.

In **Tools** there are viewers, editors and other programs made by the community. Some are
installed and updated from there, and the others take you to their page.

- [Guide to make a mod](docs/making-mods.md), step by step
- [Guide to publish a tool](docs/making-tools.md), so that players can install it from there
- [How to get your mod or your tool listed in the application](docs/publishing.md)

## Find out more

- [Contributing](CONTRIBUTING.md): ideas, bugs, translations and code
- [Documentation](docs/README.md): how it works inside
- [Security](SECURITY.md): what to do if you find a security problem
- [License](LICENSE): it's free, and you can help to improve it. To publish it somewhere else, or
  to use its code in another project, ask for permission

---

A community project, not affiliated with or endorsed by Square Enix or Disney. Kingdom Hearts and
the pictures of the themes belong to them. The mods in the screenshots are examples.

Mods and tools belong to the people who make them, and each one has its own license.

AI-assisted coding tools were used to help make this possible.
