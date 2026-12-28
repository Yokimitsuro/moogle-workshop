# Continuous integration, releases, and client updates

Every pull request and every push to `main` or `develop` runs
`.github/workflows/ci-release.yml` on Windows, Linux, and macOS. The required
checks are the production frontend build, Rust formatting, strict Clippy, the
complete Rust workspace test suite, frontend unit tests, and release-policy
tests. Building the frontend before Rust compilation also supplies the embedded
assets required by Tauri's compile-time configuration on every platform.

After all three platform test jobs pass, a push to `main` builds the packages of
Windows x64, Linux x64, macOS arm64, and macOS x64 and publishes version
`0.1.<workflow run number>`. Pushes to `develop` never create a tag or a release.
After the tests they build one AppImage to try, which stays for 14 days as a file of
that run.

Only the last job, `publish`, can write to GitHub. It starts when every package is
built, gathers them with `collect-release.mjs`, marks the code with the tag
`v<version>`, and creates the release. The release stays hidden until all of its files
are uploaded, and a missing package, signature, or upload stops it.

| File | For |
|---|---|
| `Moogle-Workshop-<version>-windows-setup.exe` | Windows installer and Windows update |
| `moogle-workshop-desktop.exe` | Windows without an installer |
| `Moogle-Workshop-<version>-linux.AppImage` | Linux, Steam Deck, and their update |
| `Moogle-Workshop-<version>-macos-*.dmg` | macOS |
| `Moogle-Workshop-<version>-macos-*.app.tar.gz` | macOS update |
| `latest.json` | Tells the installed applications about the new version |

There are no `.deb`, `.rpm`, or `.msi` packages. They cannot be updated without the
password of the administrator, or in the same folder.

## Where the downloads are

The source repository is private, so nobody else can download its releases, and an
application must never carry a token of its owner. The downloads therefore go to a
second, public repository that has only the packages.

These settings of the source repository turn it on:

| Setting | Kind | Value |
|---|---|---|
| `MOOGLE_WORKSHOP_DOWNLOADS` | variable | `owner/name` of the public repository |
| `MOOGLE_WORKSHOP_UPDATER_PUBLIC_KEY` | variable | the public key |
| `TAURI_SIGNING_PRIVATE_KEY` | secret | the private key |
| `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` | secret | only when the key has a password |
| `MOOGLE_WORKSHOP_DOWNLOADS_TOKEN` | secret | a token that can write the contents of the public repository, and nothing else |

The public repository needs at least one commit, because the tag of each version points
to it. With the first setting and without the others, the version is not built: a copy
without the key could never be updated. Without the first setting, the release stays in
the source repository and has no updates.

The token has an end date. When it ends, the `publish` job fails and the installed
applications simply see no new version, until the secret is replaced.

Keep a copy of the private key outside the computer and never commit it. The installed
applications accept only updates signed with it, so losing it means that everybody has
to download the application again by hand.

## How the application updates itself

The application looks for a new version once, when it starts. If there is one, it shows
a notice that also works with a controller. Nothing is downloaded until the user presses
the button. The application then shows the progress, checks the signature, installs the
update, and opens again. An update waits while a game is being prepared.

- **Windows:** the update is the installer without questions. It always uses the folder
  of the running program, so a copy of `moogle-workshop-desktop.exe` in any folder is
  updated in its place. The file has to keep that name. The first update also adds an
  uninstaller to the folder and the application to the list of Windows.
- **Linux and Steam Deck:** the AppImage file is replaced by the new one, with the same
  name. Its folder must be writable.
- **macOS:** the application is replaced by the new one.

Copies made before the settings existed have no address and no key. They show no notice
and need one download by hand. The same is true for copies built from the source code.

## Optional tool updates

External tools use separate, tool-specific trust policies and never share the
application updater's signing keys. The KHMelonMix adapter checks only its
official GitHub Releases API endpoint, requires strict repository URLs and a
published SHA-256 digest, and presents an explicit update action in Settings.
See [KHMelonMix integration](khmelonmix-integration.md) for archive limits,
transactional installation, and rollback behavior.
