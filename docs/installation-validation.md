# PC installation validation

Store metadata locates a product but does not prove that its selected directory
contains a plausible PC installation. Manual selection has no store metadata at
all. This layer gives both paths the same bounded, read-only structural check.

Passing this check means “validated product root”, not “supported game build”.
Game-format adapters must still identify a compatible build before any
installation write can be enabled.

## Probe ledger

| Product | Collection executable candidates | Evidence state |
| --- | --- | --- |
| kh-1.5-2.5 | KINGDOM HEARTS HD 1.5+2.5 ReMIX.exe | Filename observed read-only in a lawful Steam installation on 2026-08-28. |
| kh-2.8 | KINGDOM HEARTS HD 2.8 Final Chapter Prologue.exe | Filename observed read-only in a lawful Steam installation on 2026-08-28. |
| kh3 | KINGDOM HEARTS III.exe; KINGDOM HEARTS III/Binaries/Win64/KINGDOM HEARTS III.exe | Provisional filename/layout candidates pending confirmation against a lawful installation. |
| kh-mom | KINGDOM HEARTS Melody of Memory.exe | Provisional. Several public tools for the Epic version use this name in the root folder; not observed here. |
| kh-days-port | khdays-native.exe | Observed read-only in an installation of version 0.1.5. |
| kh-coded-port | KH coded.exe | Observed read-only in an installation of version 1.0.0. |

The first two observations record names and structural header fields only. No
game executable or byte sample is copied into the repository. The KH3 rule is
explicitly provisional and cannot move KH3 out of researching status.

## Validation algorithm

1. Resolve only one of the canonical product IDs.
2. Require a bounded, absolute, existing directory and canonicalize it.
3. Join only built-in safe relative marker paths.
4. Reject a marker whose canonical path escapes the selected root.
5. Reject an empty marker or one larger than 512 MiB.
6. Inspect only bounded DOS, PE, COFF, and optional-header fields.
7. Accept an AMD64 PE32+ program image; never execute it.

The check performs no recursion, extraction, hashing of full executables,
network access, game launch, or write. It works on Windows and can inspect the
same Windows executables from Linux/Steam Deck Proton installations.

## Tests

All positive fixtures are tiny generated PE byte arrays. Negative tests cover
missing and malformed files, wrong architecture, PE32, DLL flags, size limits,
unknown products, relative roots, and missing roots. Copyrighted game data is
never used as a fixture.
