# ADR 0001: Technology stack

Status: accepted

## Decision

- Rust stable for binary formats, domain logic, planning, transactions, CLI, and the desktop backend.
- Tauri 2 for the desktop shell.
- Svelte with TypeScript for the desktop interface. **Changed later:** the interface is made
  with React and TypeScript.
- Cargo workspace for Rust packages and pnpm for frontend packages.

## Rationale

The patching core requires bounded binary parsing, explicit error handling, streaming I/O, deterministic tests, and reuse across desktop and CLI. Tauri keeps privileged filesystem operations in Rust while allowing a modern cross-platform UI.

The project will pin dependencies in lockfiles and define a minimum supported Rust version before the first public release.
