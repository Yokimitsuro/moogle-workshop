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
