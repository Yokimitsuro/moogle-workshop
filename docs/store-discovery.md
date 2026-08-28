# Store discovery

Store discovery locates installed products. It does not imply that their game
formats or current builds are supported for modification.

## Steam milestone

The first read-only discovery implementation recognizes these official Steam
applications:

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
- `~/.local/share/Steam`, `~/.steam/steam`, and the Steam Flatpak data path on
  Linux;
- `~/Library/Application Support/Steam` on macOS.

These defaults are documented by Steam Support for the
[Windows library](https://help.steampowered.com/en/faqs/view/4578-18A7-C819-8620)
and [current-user data locations on Windows, Linux, and macOS](https://help.steampowered.com/en/faqs/view/68D2-35AB-09A9-7678).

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

## Adapter hand-off

A Steam product manifest proves the product location and distribution build;
it does not prove that any one game adapter understands the installed files.
An adapter must still positively identify its game, language/region where
relevant, executable architecture, container layout, and build fingerprint.
Until then, installation writes remain disabled.

The CLI exposes the same behavior through `khmm discover-steam`. `--root` may
be repeated for portable installs or locations that the Steam client registry
and conventional paths do not reveal.

Results are presented as exactly three product slots: 1.5+2.5, 2.8, and KH3.
Each slot is either installed or not found. The individual playable games listed
inside a collection do not become separate installations.

## Pending stores

Epic Games Store discovery will be a separate module with its own bounded
metadata parser and evidence. User-selected game directories will also have a
separate verification path so store metadata is helpful but never mandatory.
