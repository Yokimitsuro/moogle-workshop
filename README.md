# KH Mod Manager

KH Mod Manager is an independent, cross-platform Mod Manager for supported Kingdom Hearts games. It is designed to apply mods directly to installed game containers without requiring users to extract the complete game first.

The project is currently in its architecture and format-research phase. The private repository does not yet provide a usable release.

## Product boundaries

- Local-first desktop application for Windows, Linux, and Steam Deck.
- Multigame support through isolated adapters.
- Declarative mod packages, dependency resolution, conflict reporting, transactional installation, validation, backup, and rollback.
- No runtime or build dependency on OpenKh.
- No public mod server, accounts, uploads, or reviews in the initial product.
- Creator tools will be added later as optional applications that reuse the core.

See [product scope](docs/product-scope.md), [architecture](docs/architecture.md), [compatibility matrix](docs/compatibility-matrix.md), and [clean-room policy](docs/clean-room-policy.md).
