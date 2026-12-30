# Independent implementation policy

Moogle Workshop is a new implementation and must remain build-time and runtime independent from third-party mod managers. LuaBackend and Panacea, which some mods need, are not part of it: the application downloads their official versions only when the player accepts, and nothing else depends on them.

## Allowed sources

- Specifications written for this repository.
- Publicly documented file-format facts and platform APIs.
- Synthetic files created specifically for tests.
- Behavioral observations and non-sensitive hashes from lawfully owned game installations kept outside Git.
- Official store, operating-system, framework, and emulator documentation.
- The names of the files of the games, wherever they were found, if the digest of each one
  is in the packages of an owned installation. They are facts about the games.

## Prohibited inputs

- Copied or mechanically translated third-party manager source code.
- References to third-party manager assemblies, packages, executables, configuration, or extracted data directories. The
  only exception is the names of the files, as said above: never their contents.
- Committed copyrighted game files, keys, credentials, or private user data. The only
  exception is the picture of each theme, in `apps/desktop/src/assets/themes`.
- Tests whose only oracle is calling another manager at runtime.

Public behavior compatibility is acceptable; implementation dependency is not. Format discoveries must be expressed as field specifications and validated by fixtures owned by this project before production code relies on them.
