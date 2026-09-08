# Workspace verification — 2026-09-05

## Scope

Reviewed the desktop import/profile/Play flow, optional KH1 LuaBackend integration,
adapter staging, journal ownership, cancellation/recovery, translations and CI
checks. No real game installation was modified and no application or game was
launched. No commit, push, tag or release was created.

## Changes

- Existing regular `DBGHELP.dll` and `LuaBackend.toml` are reviewed as opaque
  originals. An unchecked replacement acknowledgement lists the files and explains
  collection-wide configuration effects before **Back up and play** is available.
- Runtime consent includes original hashes. Changed originals invalidate approval;
  staging and installation recheck them. Unrelated loader types, links and unknown
  files in the owned script directory remain blocked, not silently adopted.
- Originals share the container transaction's validated backups and rollback.
  Switching profiles retains the original baseline instead of backing up our DLL
  as the original. Turning mods off and playing restores the prior setup, including
  any scripts its old configuration loaded. Unrelated script files are not modified.
- Regression fixtures exercise cancellation and interruption on both sides of all
  five file replacements, recovery after reopening, retry, profile switching and
  files changed after review/staging. All loader bytes in these tests are synthetic.
- Corrected a CSS regression test that received an empty Vitest CSS transform;
  it now reads the stylesheet directly. Updated the old missing-parent negative
  test to target a replacement, since adding an owned directory is now supported.

## Automated results

- `cargo test --workspace --all-features --quiet`: **208 passed, 1 ignored**.
  The ignored test downloads a large public third-party repository; it was not run.
- `pnpm --dir apps/desktop test`: **98 passed** across 21 files.
- `node --test .github/scripts/release-config.test.mjs`: **2 passed**.
- `pnpm --dir apps/desktop build`: TypeScript and production frontend build passed.
- `cargo fmt --all --check` and `git diff --check`: passed.
- `cargo clippy --workspace --all-targets --all-features -- -D warnings`: passed.
- `pnpm --dir apps/desktop tauri build --debug --no-bundle`: passed; executable
  at `target/debug/moogle-workshop-desktop.exe`. Not opened. MSVC printed
  informational import-library creation messages surfaced as `linker_messages`
  warnings by Rust; they did not fail tests or the native build.

## Remaining validation

Synthetic tests do not establish retail gameplay compatibility. A user-controlled
KH1 install/play/restore cycle is still required. KH2 structured recipes, Panacea,
Archipelago sessions, other stores/builds and Steam Deck remain separately gated.
Native runtime/scripts are explicitly trusted, not sandboxed by this integration.
