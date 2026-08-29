# Independent implementation policy

Moogle Workshop is a new implementation and must remain build-time and runtime independent from OpenKh.

## Allowed sources

- Specifications written for this repository.
- Publicly documented file-format facts and platform APIs, with sources recorded in the relevant format document.
- Synthetic files created specifically for tests.
- Behavioral observations and non-sensitive hashes from lawfully owned game installations kept outside Git.
- Official store, operating-system, framework, and emulator documentation.

## Prohibited inputs

- Copied or mechanically translated OpenKh source code.
- References to OpenKh assemblies, NuGet packages, executables, configuration, or extracted data directories.
- Committed copyrighted game files, keys, credentials, or private user data.
- Tests whose only oracle is calling OpenKh at runtime.

Public behavior compatibility is acceptable; implementation dependency is not. Format discoveries must be expressed as field specifications and validated by fixtures owned by this project before production code relies on them.
