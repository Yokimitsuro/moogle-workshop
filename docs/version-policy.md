# Toolchain version policy

Checked against official upstream sources on 2026-08-28.

## Runtime and compiler baselines

| Technology | Project baseline | Upstream support model | Policy |
| --- | --- | --- | --- |
| Node.js | 24.20.0 (Krypton) | Latest LTS line | Pin the current patched release of Node 24 for desktop frontend tooling. Review every Node 24 security release and move to the next LTS after its ecosystem has stabilized. |
| Rust | 1.98.0 stable | No LTS line; only the newest stable release is supported upstream | Pin the exact stable toolchain in rust-toolchain.toml. Review each stable/security release and update after the workspace passes all checks. |
| Tauri | 2.11.x stable | Stable semantic-versioned releases; no LTS designation | Use the latest stable Tauri 2 patch available when the desktop app is scaffolded. Keep Rust and JavaScript Tauri packages aligned through lockfiles. |

Only Node.js is described as LTS. Calling a Rust or Tauri release “LTS” would be inaccurate.

## Dependency rules

- Commit Cargo.lock and the future frontend lockfile so releases are reproducible.
- Prefer maintained stable releases. Do not use beta, release-candidate, nightly, or git dependencies in production builds without a written ADR.
- Minor and patch dependency updates must pass formatting, strict linting, all tests, and package/security fixtures.
- Major upgrades require a compatibility review. “Latest” is not permission to silently accept a breaking format or security change.
- The Node version files are present before the UI scaffold so contributors do not accidentally generate it with a Current or EOL runtime.

## Official references

- [Node.js releases](https://nodejs.org/en/about/previous-releases)
- [Rust 1.98.0 announcement](https://blog.rust-lang.org/2026/08/20/Rust-1.98.0/)
- [Rust release channels and maintenance](https://doc.rust-lang.org/nightly/book/appendix-07-nightly-rust.html)
- [Tauri ecosystem releases](https://v2.tauri.app/release/)
