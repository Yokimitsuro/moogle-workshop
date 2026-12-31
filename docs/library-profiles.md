# Local mod library and profiles

The manager keeps package discovery separate from game modification. Importing a
`.khmod` copies the package into the application library and records its validated
metadata and absolute path; it does not extract package contents or write to a
game installation.

## Where the mods are

| Files | The mods | The files prepared to play |
|---|---|---|
| Windows | `%APPDATA%\io.github.yokimitsuro.moogleworkshop\packages` | `%LOCALAPPDATA%\io.github.yokimitsuro.moogleworkshop\pc-hd-profile-cache` |
| Linux | `~/.local/share/io.github.yokimitsuro.moogleworkshop/packages` | `~/.cache/io.github.yokimitsuro.moogleworkshop/pc-hd-profile-cache` |
| macOS | `~/Library/Application Support/io.github.yokimitsuro.moogleworkshop/packages` | `~/Library/Caches/io.github.yokimitsuro.moogleworkshop/pc-hd-profile-cache` |

**Settings › Mods folder** moves both to a folder of the user's choice, which has the
subfolders `packages`, `import-staging`, `pc-hd-profile-cache` and `khmelonmix-profiles`,
which has the Nintendo DS games with mods and their saved games. The choice is saved in
`mods-folder.json`, next to `library.json`.

- The folder must be writable and outside the games.
- The mods are copied first, or linked in the same disk. Then the library and the choice
  change together, and only after that the old files are deleted. An error or a
  cancellation deletes the new copies and leaves everything as it was.
- Prepared files are not moved, because a game may still read them. Each game is prepared
  in the new folder the next time that it is played, and its old files are deleted then.
- If the disk of the folder is not connected, no mod can be added, no profile with mods
  can be played, and the application explains why.

## What is saved

The reusable `moogle-library` crate models:

- immutable package releases identified by mod ID and semantic version;
- package dependencies, declared conflicts, and compatible variants;
- named profiles targeting a game edition;
- one selected package variant per mod in a profile;
- explicit enabled state and deterministic integer priority;
- the profile currently selected by the desktop UI;
- the installation of the game that a profile uses, when the user chose one.

The favorite mods are not part of the library. The interface remembers them by their
identifier, so an update keeps them. They go first in the list of mods, which can show only them, and when a mod is
added to a profile, and they never change the order of the mods of a profile.

A collection can be installed twice, for example from Steam and Epic, or in an older
version that a mod needs. The profile then shows both and uses the chosen folder to play.
Without a choice it is the one of Steam. A chosen folder that disappears is an error: the
profile never changes another installation instead.

The state has bounded collection and text sizes, rejects dangling references,
and can be validated after deserialization. Package paths must be absolute local
`.khmod` paths. The separate `moogle-library-store` crate loads at most 16 MiB
of JSON and atomically replaces valid state from a temporary file in the same
directory. The model itself performs no filesystem writes.

The lowest priority number is the top of the list, and the mod at the top wins. The
resolver turns the numbers into the order in which the mods are applied, so the top one
goes last. Two mods with the same number are ordered by their identifier and version.

When a required dependency has several matching releases, assignment uses the
highest semantic version. Build metadata carries no order, and every Git import is
`0.0.0+git.<commit>`, so equal versions are decided by the most recent import.

## New versions of the mods

The application looks for new versions when it opens, and again when *My mods* is opened
ten minutes later or more. **Check for updates**, in *My mods*, does it at once and says the
result. Mods that came as a file are not checked.

- A mod of a repository keeps the address and the commit that was downloaded. The server
  is asked for its last commit with the first request that `git` makes, and only the start
  of the answer is read. Nothing is downloaded and nothing about the user is sent.
- If the files of the mod are in a [release](external-mod-sources.md#files-of-a-release), GitHub is
  also asked for the name of the last one.
- Each repository is asked once. A server that does not answer is ignored until the next
  time. If the repository changed its name, the redirection is followed inside the same
  server, also to download it. The mod keeps its identifier.
- **Update** imports the last version like any other mod, together with the mods that it
  needs. Then the library changes in one step: every profile that had the mod gets the new
  version, and the old copy is deleted. An error or a cancellation changes nothing.
- Only what changes is downloaded. The server first gives the names of the new files and
  their digests, without their contents. The files with the same digest are taken from the
  installed mod, and then only the ones that the new `mod.yml` names are downloaded. The
  result is the same as with the whole repository. If the server does not accept it, or
  anything goes wrong, the whole repository is downloaded.
- In each profile the mod keeps its place and whether it is on. Its options are found again
  by name, because their number can change between versions. The ones that do not exist any
  more are lost, and new ones are off.
- Turning on an option turns off the others of its group.
- The optional parts that were not chosen when the mod was added are not downloaded by an update either.
  To get them, the mod is added again: the review marks the options that are already on, and what the
  player answers there is used in every profile that has the mod.
- If the new version needs another mod, the profile gets it too, on only if the mod is on.
- A profile where the new version does not work keeps the old one.
- Adding again the link of a mod that is already in the library also updates it.
- The game changes the next time that it is played. New Lua or DLL files need the
  approval of the user, as always.

Game-specific compatibility remains declarative. Profiles and library records
use stable game and edition identifiers, while adapters retain responsibility
for interpreting builds, stores, assets, and installation formats.

Profiles can be made for the games whose mods can be installed. Changing a profile only
saves the library; the game changes when it is played.
