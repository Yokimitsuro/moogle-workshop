# Continuous integration, releases, and client updates

Every pull request and every push to `main` or `develop` runs
`.github/workflows/ci-release.yml` on Windows, Linux, and macOS. The required
checks are the production frontend build, Rust formatting, strict Clippy, the
complete Rust workspace test suite, frontend unit tests, and release-policy
tests. Building the frontend before Rust compilation also supplies the embedded
assets required by Tauri's compile-time configuration on every platform.

After all three platform test jobs pass, a push to `main` builds Windows x64,
Linux x64, macOS arm64, and macOS x64 installers. Pushes to `develop` never
create a tag or a release. After the tests they build one AppImage to try, which stays
for 14 days as a file of that run. The release workflow
assigns the monotonic SemVer `0.1.<workflow run number>`, creates tag
`v<version>`, and uploads every installer to a draft GitHub release. A final job
publishes it only after all four installers succeed. A failed test prevents the
release jobs, while a failed package keeps an incomplete release safely in
draft.


## Signed updater channel

The client uses the official Tauri updater and process plugins. It checks once
at startup, shows a prominent controller-focusable banner when a newer SemVer is
available, reports download progress, verifies Tauri's mandatory signature,
installs only after explicit user activation, and then relaunches. Windows uses
the passive installer mode.

Release configuration is generated only inside CI. Signed update bundles and
`latest.json` are enabled when all of these repository settings exist:

- Actions variable `MOOGLE_WORKSHOP_UPDATER_ENDPOINT`: final HTTPS static JSON or dynamic
  update endpoint;
- Actions variable `MOOGLE_WORKSHOP_UPDATER_PUBLIC_KEY`: complete public updater key;
- Actions secret `TAURI_SIGNING_PRIVATE_KEY`: matching private key;
- optional secret `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`.

The private key must also have an offline backup. Losing it prevents publishing
updates accepted by already installed clients. It must never be committed.

Until those settings exist, CI still creates normal installer releases but does
not create signed updater artifacts. Development and browser-preview builds
silently ignore the intentionally absent update endpoint.

## Optional tool updates

External tools use separate, tool-specific trust policies and never share the
application updater's signing keys. The KHMelonMix adapter checks only its
official GitHub Releases API endpoint, requires strict repository URLs and a
published SHA-256 digest, and presents an explicit update action in Settings.
See [KHMelonMix integration](khmelonmix-integration.md) for archive limits,
transactional installation, and rollback behavior.

## Private source repository boundary

This source repository is private. Anonymous installed clients cannot download
its private GitHub release assets, and embedding a GitHub token in the client is
not acceptable. The updater endpoint and every bundle URL it returns must
therefore use either the owner's HTTPS server or a separate public binary-only
release channel. The server must return Tauri's documented signed update JSON;
it does not host mods, accounts, reviews, or any deferred catalog functionality.
