# Toolchain version policy

Checked against official upstream sources on 2026-08-28.

## Runtime and compiler baselines

| Technology | Project baseline | Upstream support model | Policy |
| --- | --- | --- | --- |
| Node.js | 24.20.0 (Krypton) | Latest LTS line | Pin the current patched release of Node 24 for desktop frontend tooling. Review every Node 24 security release and move to the next LTS after its ecosystem has stabilized. |
| Rust | 1.98.0 stable | No LTS line; only the newest stable release is supported upstream | Pin the exact stable toolchain in rust-toolchain.toml. Review each stable/security release and update after the workspace passes all checks. |
| Tauri | 2.11.5 core; 2.11.4 CLI; 2.11.1 JS API | Stable semantic-versioned releases; no LTS designation | Keep the Rust and JavaScript Tauri packages exact and aligned through lockfiles. |
| React | 19.2.8 | Stable releases; no LTS designation | Use the latest patched stable React line and avoid server-only features in the local desktop shell. |
| Vite | 8.2.2 | Stable releases; no LTS designation | Pin the build tool and its React plugin exactly. |
| TypeScript | 7.0.2 | Stable releases; no LTS designation | Keep strict checking enabled and pin the native compiler exactly. |
| pnpm | 11.24.0 | Stable releases; no LTS designation | Record the exact package manager in package.json and verify the lockfile supply-chain policy. |

Only Node.js is described as LTS. Calling Rust, Tauri, React, Vite,
TypeScript, or pnpm “LTS” would be inaccurate.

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
- [React versions](https://react.dev/versions)
- [Vite releases](https://vite.dev/blog)
- [TypeScript releases](https://devblogs.microsoft.com/typescript/)
