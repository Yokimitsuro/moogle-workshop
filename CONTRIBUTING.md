# Contributing

Thank you for helping! Ideas, bugs, translations and code are welcome, in English or in Spanish.
Please follow the [code of conduct](CODE_OF_CONDUCT.md).

## Ideas and bugs

Press **Report a problem** in the application, above **Settings**: it needs no account, and it accepts
pictures and a save. Or [open an issue](https://github.com/Yokimitsuro/moogle-workshop/issues). If something fails, say:

- which game it is, and whether it comes from Steam or Epic;
- your system, and the version of Moogle Workshop;
- the mod, with a link if it has one;
- what you did, and the message that you saw. A screenshot helps.

Do not attach files of the games or ROMs. For a security problem, see [SECURITY.md](SECURITY.md).

## Translations

If something sounds strange in your language, tell us or change it. One sentence is enough.

- The application: `apps/desktop/src/i18n/locales`. [Languages](docs/localization.md) explains the
  files, and how to add a new language.
- The README: `docs/readme`. All of them must have the same sections and links.

## Mods and tools

They stay in your own repository. [Show your mods and tools](docs/publishing.md) explains how to get
them listed in the application.

## Code

For a big change, open an issue first, so nobody works for nothing. Start from the `develop` branch
and send the pull request to it. `main` only gets what is going to be published.

### Build it

You need Rust 1.98.0, Node.js 24.20.0 and pnpm 11.24.0.

```sh
corepack enable
corepack prepare pnpm@11.24.0 --activate
pnpm --dir apps/desktop install --frozen-lockfile
pnpm --dir apps/desktop tauri build --no-bundle
```

The result is `target/release/moogle-workshop-desktop.exe`. To work on the interface and see the
changes at once, use `pnpm --dir apps/desktop tauri:dev`.

### Check it

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo test --workspace --all-features
pnpm --dir apps/desktop build
pnpm --dir apps/desktop test
node --test .github/scripts/*.test.mjs
```

GitHub runs the same checks on Windows, Linux and macOS. What reaches `main` and passes them is
published as a new version; see [releases and updates](docs/release-and-updates.md).

### Where things are

| Folder | Content |
|---|---|
| `crates/` | The logic, in small Rust libraries: formats, games, profiles, stores and installation |
| `apps/desktop/src/` | The interface, with one folder for each part of the application |
| `apps/desktop/src-tauri/` | The native side of the application |
| `apps/cli/` | A command-line tool for checks |
| `docs/` | How each part works |

Start with the [architecture](docs/architecture.md). The [index of the documentation](docs/README.md)
has every page.

### What to keep in mind

- Add a test for what you change.
- Do not copy code from other mod managers. The
  [independent implementation policy](docs/clean-room-policy.md) says what can be used.
- Never add files of the games, keys or personal data. Tests use invented files.
- The player comes first: simple words, and nothing on the screen that they don't need.

## The license of your work

You keep the rights over what you send. By sending it, you allow the project to use it, change it and
publish it, as section 4 of the [license](LICENSE) explains.
