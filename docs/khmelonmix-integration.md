# KHMelonMix integration

## Scope

Moogle Workshop can install and launch the pinned Windows x86-64 build of
KHMelonMix 0.9.3 for a validated KINGDOM HEARTS HD 1.5+2.5 installation. The
integration is optional and is not part of profile composition.

The release archive is obtained from the project's public GitHub release. Its
URL, byte length and SHA-256 digest are fixed in the core integration crate.
The archive is rejected unless its complete directory, entry sizes, archive
digest and retained executable digest match the recorded release.

Reference: <https://github.com/vitor251093/KHMelonMix/releases/tag/v0.9.3>

## Installation boundary

Only `MelonMix.exe` is retained and transactionally installed at:

```text
<collection>/Image/melon/MelonMix.exe
```

Moogle Workshop deliberately does not install the replacement collection
launcher, batch files or icon files present in the upstream archive. Launches
are direct and pass an absolute, user-selected ROM path as the argument to the
verified executable. No shell command is involved.

The tool has its own transaction owner and journal below `Image`. This keeps
its backup and recovery lifecycle independent from game-profile transactions
at the collection root. Cancellation before or during commit rolls back the
operation. Restoration is not cancellable after it begins.

An unmanaged file at the destination is never overwritten silently. The UI
requires explicit replacement confirmation, and the original digest and bytes
are recorded by the transaction engine before publication.

## ROM boundary

The user selects a directory containing `days.nds`, `recoded.nds`, or both.
ROMs remain in that directory: they are inspected read-only, never copied into
the collection, cached, uploaded or included in a transaction.

The selection is stored per canonical collection root in application data.
Before every launch, the directory and selected ROM are validated again. A
launch fails closed when the executable, configuration or requested ROM is
missing or structurally invalid.

## Platform status

Automatic installation is currently limited to Windows x86-64 because that is
the pinned artifact validated by this adapter. Other platforms report the
limitation without downloading or modifying files. Additional releases should
be added as separate pinned artifact specifications, not as conditional trust
in arbitrary archives.
