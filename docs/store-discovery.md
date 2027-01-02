# Store discovery

Store discovery locates installed products. It does not imply that their game
formats or current builds are supported for modification.

## Steam

These are the official applications of Steam that it recognizes:

| App ID | Product | Playable game IDs exposed to adapters |
| --- | --- | --- |
| `2552430` | KINGDOM HEARTS -HD 1.5+2.5 ReMIX- | `kh1-final-mix`, `kh-re-chain-of-memories`, `kh2-final-mix`, `kh-birth-by-sleep-final-mix` |
| `2552440` | KINGDOM HEARTS HD 2.8 Final Chapter Prologue | `kh-dream-drop-distance-hd`, `kh-0.2-birth-by-sleep` |
| `2552450` | KINGDOM HEARTS III + Re Mind | `kh3-remind` |

The application IDs and collection contents are taken from the official Steam
product pages:

- <https://store.steampowered.com/app/2552430/>
- <https://store.steampowered.com/app/2552440/>
- <https://store.steampowered.com/app/2552450/>

Cinematic-only collection entries are not advertised as playable game IDs.

## Trust boundary

The discovery API first checks conventional current-user Steam locations:

- the registered Steam client path and `Program Files` defaults on Windows;
- `~/.local/share/Steam`, `~/.steam/steam`, and the folders of Steam from Flatpak on
  Linux;
- the Windows folders of Steam in each bottle of CrossOver on macOS, because the Steam for
  Mac does not have these games: see [Games on a Mac](mac.md).

These defaults are documented by Steam Support for the
[Windows library](https://help.steampowered.com/en/faqs/view/4578-18A7-C819-8620)
and [current-user data locations on Windows and Linux](https://help.steampowered.com/en/faqs/view/68D2-35AB-09A9-7678).

It also accepts explicit Steam roots, library roots, or `steamapps` directories
as fallbacks. It may follow additional existing libraries declared by a bounded
`libraryfolders.vdf`, but it does not recursively scan arbitrary disks.

For each known app it reads only:

- `steamapps/libraryfolders.vdf`, when present;
- `steamapps/appmanifest_<app-id>.acf`;
- filesystem metadata needed to confirm that `steamapps/common/<installdir>` is
  an existing directory.

It never writes to Steam or game directories. Metadata size, library count,
application ID, install path, and numeric build ID are validated. Malformed
metadata becomes a warning so one broken library cannot hide valid siblings.

The resulting product evidence includes the app ID, build ID, install root,
optional Steam state flags, and product name. State flags are retained without
interpreting undocumented bits.

The separate write-time `ensure_installation_idle` guard accepts only the
conservative manifest state `4` with no outstanding download/staging counters
and returns a bounded manifest snapshot for revalidation. Unknown states are
blocked rather than decoded as undocumented flags. This lets Steam stay open
without promising exclusive access against updates. See
[Play preparation](profile-play-workflow.md).

## Adapter hand-off

A Steam product manifest proves the product location and distribution build;
it does not prove that any one game adapter understands the installed files.
An adapter must still positively identify its game, language/region where
relevant, executable architecture, container layout, and build fingerprint.
Until then, installation writes remain disabled.

The CLI exposes the same behavior through `moogle-workshop discover-steam`. `--root` may
be repeated for portable installs or locations that the Steam client registry
and conventional paths do not reveal.

Results are presented as six product slots: 1.5+2.5, 2.8, KH3, Melody of Memory, and the PC
ports of 358/2 Days and coded. Steam does not sell Melody of Memory, so it is only looked for
in Epic. The ports are in no store: they are found by their installer, on Windows. Each slot is either installed or not found. The individual playable games listed
inside a collection do not become separate installations.

## Epic Games Store

On Windows, Epic discovery reads the list of each launcher:

- the new one, from December 2026: `%LocalAppData%/com.epicgames.eglv2/installations.jsonl`. It
  adds a line for each change, so the last line of each game is the one that counts. A game
  without a version is still downloading, and one without a folder was removed;
- the old one: `%ProgramData%/Epic/UnrealEngineLauncher/LauncherInstalled.dat`.

Additional manifest paths can be supplied for portable, Wine, or externally managed
installations. It never scans other launcher data or game directories.

The parser accepts at most 10,000 entries from a 16 MiB manifest. Unrelated
products are ignored. A known entry must have the expected namespace, an
existing bounded absolute install path, a version, and non-empty Epic identity
fields. Duplicate entries remain one product slot, and emit a warning when the folder is another.

On Linux the games of Epic are installed with Heroic. Discovery reads its list of installed
games and, for each one, the namespace that Epic gives it, with the same limits. See
[Linux and Steam Deck](steam-deck-validation.md).

On a Mac it reads the list of Heroic too, and the one of the launcher in each bottle of
CrossOver. See [Games on a Mac](mac.md).

The official product pages establish the Epic products:

- <https://store.epicgames.com/p/kingdom-hearts-hd-1-5-2-5-remix>
- <https://store.epicgames.com/p/kingdom-hearts-hd-2-8-final-chapter-prologue>
- <https://store.epicgames.com/p/kingdom-hearts-iii>
- <https://store.epicgames.com/p/kingdom-hearts-melody-of-memory>

Their public catalog namespaces are recorded in the shared product catalog and
cross-referenced against public catalog records:

- <https://egdata.app/sandboxes/4158b699dd70447a981fee752d970a3e>
- <https://egdata.app/sandboxes/c8ff067c1c984cd7ab1998e8a9afc8b6>
- <https://egdata.app/sandboxes/0712176b5e3e49bfa8866c0ee1359f2d>
- <https://github.com/erri120/egs-db/tree/main/data-dump/namespaces/3671db367c594e2ab5020105dc52dc65>

Epic support remains `researching` until these identifiers and versions are
confirmed against lawful real installations and later game-adapter checks.

## PC ports

The ports of 358/2 Days and coded are not in any store. Each one has its own installer,
which leaves its folder and version in the list of installed programs of Windows. Only the
two known names of that list are read, first for the user and then for the computer. A
folder that no longer exists is ignored.

## Manual selection

User-selected directories and store-discovered roots share the bounded
collection-executable validation described in
[PC installation validation](installation-validation.md). Store metadata is
helpful but never mandatory. This structural check still does not replace the
adapter evidence required before writes are enabled.

The desktop remembers one validated folder per collection. It is validated again
on every start and detection; a folder that is unavailable stays listed with the
reason until it returns or the user forgets it. Several installations of one collection
can be listed at once, and [each profile chooses its own](library-profiles.md).
