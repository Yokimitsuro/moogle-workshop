# Compatibility matrix

Status values are `planned`, `researching`, `experimental`, and `supported`. Nothing is `supported` until detection, plan, application, game launch, and rollback have passed on the listed edition and build.

| Family | Game or collection | Distribution | Host | Status |
|---|---|---|---|---|
| PC HD packages | Kingdom Hearts HD 1.5+2.5 ReMIX titles | Steam | Windows / Proton | researching |
| PC HD packages | Kingdom Hearts HD 1.5+2.5 ReMIX titles | Epic Games Store | Windows / Proton | researching |
| PC HD packages | Kingdom Hearts HD 2.8 Final Chapter Prologue titles | Steam | Windows / Proton | researching |
| PC HD packages | Kingdom Hearts HD 2.8 Final Chapter Prologue titles | Epic Games Store | Windows / Proton | researching |
| Modern PC packages | Kingdom Hearts III + Re Mind | Steam | Windows / Proton | researching |
| Modern PC packages | Kingdom Hearts III + Re Mind | Epic Games Store | Windows / Proton | researching |
| PS2 | Kingdom Hearts, Kingdom Hearts II, Re:Chain of Memories | Emulator/export | Windows / Linux | planned |
| PSP | Birth by Sleep | Emulator/export | Windows / Linux | planned |
| Nintendo 3DS | Dream Drop Distance | Emulator/export | Windows / Linux | planned |

Non-playable cinematic collections and discontinued online/mobile titles require separate product decisions and are not implied by the rows above.

Melody of Memory is outside the current three-installation Mod Manager scope and
requires a separate future product decision.

Steam Deck is included through the Windows/Proton host rows, but is not yet a
supported claim. The required hardware and SteamOS checks are tracked in
[Steam Deck validation](steam-deck-validation.md).

## Current read-only evidence

On 2026-08-31 an independent `moogle-formats-bar` core was added for bounded
directory reading and staged, copy-on-write payload replacement in KH2 BAR
containers. Synthetic regression cases were authored but not executed in that
turn (tests are on demand). It is not yet wired into the desktop or PC package
adapter. No title/build status changes: package access, structured recipes,
transactional installation/recovery and native runtime loading remain pending.

The desktop library distinguishes seven playable games from the three installation
roots. Profiles store both game and edition; variants must match both. Legacy
collection profiles are preserved but cannot be used for new desktop assignments
or plans until replaced with a game-scoped profile.

On 2026-08-30 the six individual executable paths for 1.5+2.5 and 2.8 were
observed read-only in owned Steam installations. The paths are listed in
the product catalog. Direct Windows launching validates the requested game and
bounded PE executable, then starts that executable without collection-launcher
fallback. Game startup has not yet been tested; Epic layouts and KH3 paths remain
experimental. Native Linux/Steam Deck direct launching needs explicit Proton
integration and currently returns an explanatory error, never a collection launch.

On 2026-08-28, Steam builds 15194255 (1.5+2.5) and 15194283 (2.8) were
autodetected and passed the bounded collection-executable PE validation on
Windows. This does not change their researching status: container parsing,
staged output validation, launch testing, and rollback testing remain pending.

On 2026-08-30, public Unreal packaging documentation and the KH3Randomizer
project were recorded as behavioral evidence that KH3 `.pak` mods are commonly
placed under `KINGDOM HEARTS III/Content/Paks/~mods`. Moogle Workshop currently
downloads these files only to its own quarantine. The KH3 rows remain
`researching` until the path and complete transactional lifecycle are validated
against lawful Steam and Epic installations.
