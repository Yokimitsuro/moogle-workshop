# Continuous integration, releases, and client updates

Every pull request and every push to `main` or `develop` runs
`.github/workflows/ci-release.yml` on Windows, Linux, and macOS. The required
checks are the production frontend build, Rust formatting, strict Clippy, the
complete Rust workspace test suite, frontend unit tests, and release-policy
tests. Building the frontend before Rust compilation also supplies the embedded
assets required by Tauri's compile-time configuration on every platform.

A push to `main` also builds the packages of Windows x64, Linux x64, macOS arm64, and
macOS x64. When the three platform test jobs and the four packages are ready, it
publishes version `0.1.<workflow run number>`. A commit with `[skip ci]` in its message,
such as a change of the README, publishes nothing. Pushes to `develop` never create a tag
or a release. After the tests they build one AppImage to try, which stays for 14 days as a
file of that run.

Only the last job, `publish`, can write to GitHub. It starts when every test passes and
every package is built, gathers them with `collect-release.mjs`, and creates the release
with the tag `v<version>`. The release stays hidden until all of its files are uploaded,
and a missing package, signature, or upload stops it. A Mac package that needs a library
that a Mac does not have stops it too, and so does a Windows installer that leaves something
behind: `check-windows-installer.ps1` installs, updates and removes it.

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

The releases are in this same repository, and the application looks for its updates
there. An application must never carry a token of its owner, so the repository has to be
public.

These settings of the repository are needed to publish:

| Setting | Kind | Value |
|---|---|---|
| `MOOGLE_WORKSHOP_UPDATER_PUBLIC_KEY` | variable | the public key |
| `TAURI_SIGNING_PRIVATE_KEY` | secret | the private key |
| `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` | secret | only when the key has a password |

Without the keys the version is not built, because a copy without them could never be
updated.

Keep a copy of the private key outside the computer and never commit it. The installed
applications accept only updates signed with it, so losing it means that everybody has
to download the application again by hand.

## How the application updates itself

The application looks for a new version when it starts, and when the player presses
**Check for updates** in Settings. If there is one, it shows a notice that also works with
a controller. Nothing is downloaded until the user presses
the button. The application then shows the progress, checks the signature, installs the
update, and opens again. An update waits while a game is being prepared.

The first time that the new version is open, a window says what it brings. The player can
see it again in Settings. The texts are in `apps/desktop/src/features/updates/news.ts`:
before publishing changes that a player can see, add an entry there with the next number,
and its translations. A version without a new entry shows no window.

- **Windows:** the update is the installer without questions. It always uses the folder
  of the running program, so a copy of `moogle-workshop-desktop.exe` in any folder is
  updated in its place. The file has to keep that name. In a copy without `uninstall.exe`
  next to it, which was never installed, only the program changes: see
  `apps/desktop/src-tauri/windows/installer.nsh`. Up to 0.1.93, the update also added an
  uninstaller to the folder and the application to the list of Windows.
- **Linux and Steam Deck:** the AppImage file is replaced by the new one, with the same
  name. Its folder must be writable.
- **macOS:** the application is replaced by the new one.

Copies made before the first release have no address and no key. They show no notice and
need one download by hand. The same is true for copies built from the source code, and
Settings says so.

## Optional tool updates

External tools use separate, tool-specific trust policies and never share the
application updater's signing keys. The KHMelonMix adapter checks only its
official GitHub Releases API endpoint, requires strict repository URLs and a
published SHA-256 digest, and presents an explicit update action in Settings.
See [KHMelonMix integration](khmelonmix-integration.md) for archive limits,
transactional installation, and rollback behavior.
