# External mod sources

## Product boundary

A mod is downloaded only after the user provides or chooses a source and
explicitly requests its download. The catalog described below lists public GitHub
repositories; it is loaded when the user opens it. The repositories of the mods in the
library are only asked for [their last version](library-profiles.md#new-versions-of-the-mods);
downloading it needs a click. Local `.khmod` inspection and profile planning never require the
network.

## Catalog

The catalog lists GitHub repositories that carry the topic `moogle-workshop` and a game
topic. Both are required. Who builds the application can add one more topic with the
`MOOGLE_WORKSHOP_EXTRA_TOPIC` variable; published versions have none. The game topic is
any name the importer accepts in `mod.yml`: `kh1`, `kh2`, `recom`, `bbs`, `kh3d`,
`kh02`, `kh3`, `khmom` (Melody of Memory), `khrecoded` for the DS game, and `khdays` and `khcoded`
for the PC ports. Missing-Link has `khml`, but its mods cannot be added yet.
Repositories that already have `com`, `ddd` or `missing-link` are listed too.

A repository without `mod.yml` in its root cannot be added, for example a mod
with its own installer. It is still listed, but its only action opens its GitHub
page, as for every mod of the games that cannot be added yet. The mods of the PC ports
are folders without a recipe, so they are not checked for `mod.yml`. The ones of Melody of Memory
are, because most of them have an installer; one that is only folders can be added with its link.

GitHub answers ten searches a minute without an account. One load therefore asks
for every repository with the mod topic, 100 per page and ten pages at most,
and games, text search and order are applied locally. The list is kept in memory
for 15 minutes. When a card is scrolled into view, the application checks for
`mod.yml` and reads the picture from `icon.png`, with the same size and format checks as packaged icons.

Being listed is not a review. Adding a mod fills in its link in Add mods and
follows the same acknowledgement, inspection and import as any other source. The
interface passes only `Owner/Name` to the native side, which builds the address.

The programs to make mods have their own list, with the topic `moogle-workshop-tool`. See
[How Tools works](tools.md).

### Links in web pages

A page can have a link such as `moogle-workshop://add/Owner/Name`. It opens the application with
that repository in Add mods, as if it was chosen in the catalog. Any page can have one, so a link
never adds anything by itself: the player has to accept and press the button, as always. Links of
any other form are ignored.

The installer and the application for Mac tell the system that these links are theirs. The
portable version and the AppImage do it each time that they start, so they have to be opened once.
If the application is already open, the link goes to that window.

### Nexus Mods

The catalog can change to Nexus Mods. It shows one card for each game, and choosing one
opens its page in the browser, with the text of the search if there is any. Nothing is
downloaded and the list of Nexus is not read: its rules ask every public application to be
registered first. The player downloads the file there and adds it as any other file. The
native side builds the address from the game; `coded` has no page in Nexus.

## Accepted source references

The URL intake recognizes:

- any HTTPS Git repository URL, including self-hosted GitLab, Gitea, Forgejo,
  or similar services;
- `owner/repository` shorthand as a convenience for GitHub repositories;
- a direct HTTPS `.khmod` URL;
- a direct HTTPS `.pak` URL for Birth by Sleep 0.2 or Kingdom Hearts III;
- `.kh1pcpatch`, `.kh2pcpatch`, `.compcpatch`, `.bbspcpatch`, and
  `.dddpcpatch` files used by KHPCPatchManager;
- `.days` projects for 358/2 Days, both the [PC port](ports-adapter.md) and the
  [ROM](khmelonmix-integration.md);
- `.recoded` projects for the ROM of Re:coded.

Recognizing a source does not make it installable. A source becomes installable
only after its package translator can emit bounded declarative operations and
the matching game adapter can stage and validate them transactionally.

## Required user disclosure

Before any external download or installation, the UI must say that:

- the content is hosted and maintained by a third party;
- it has not been reviewed or verified by Moogle Workshop;
- the user installs it at their own risk;
- the original author, source page, and any available license remain visible.

The acknowledgement never weakens validation. It cannot enable path traversal,
arbitrary filesystem destinations, scripts, native executables, unsupported
operations, unknown game builds, or direct in-place patching.

## Download boundary

Direct package downloads run in the Rust application layer, not in UI code.
The downloader requires HTTPS on port 443, disables redirects and system
proxies, rejects credentials and local/private/reserved destinations, pins
validated DNS results, applies time and byte limits, streams into an
application-owned staging file, and calculates SHA-256. A valid `.khmod` is then
fully verified and promoted into the library. An Unreal `.pak` requires an
explicit game choice and is streamed into a game-scoped native `.khmod` wrapper,
verified, and promoted through the same library boundary. The five
KHPCPatchManager archives are downloaded into temporary staging, structurally
inspected as bounded legacy ZIP containers, and shown in the same `mod.yml`
review used by repositories before conversion. They are published only after
translation and complete native verification.

The local picker accepts the same five archive extensions, `.days` and `.recoded`. A `.zip` can have
a mod with `mod.yml` or the folders of a mod of the [PC ports or Melody of Memory](ports-adapter.md). It also accepts a
single `.pak` or a `.zip` containing one or more PAK files. A PAK ZIP containing
`mod.yml` is always treated as a legacy archive instead of being silently
reinterpreted. All PAK entries in a plain bundle are hashed and wrapped together
as one game-scoped native mod; unrelated documentation entries are not copied.

The `.pak` extension is only a source classification; it is not proof that the
file is a valid or safe Unreal archive. The experimental adapter treats it as
opaque, digest-bound content and writes only manager-owned filenames under the
allowlisted 0.2 or KH3 `Content/Paks/~mods` directory. See the
[Unreal PAK adapter](unreal-pak-adapter.md). UE5
`.utoc`/`.ucas` containers are a separate future format and are not silently
treated as KH3 `.pak` mods.

## Files of a release

A `mod.yml` can name files of the last release of its repository in `download`. They only come from
that repository, which must be on GitHub. [How to make a mod](making-mods.md#large-files) has the
examples.

- The review only asks for the list of files. It shows how much they take, and they are downloaded when
  the player adds the mod.
- A `.zip` is never saved. Its list of files is at its end, so that part is read first and every name,
  size and path is checked. Then each file is read from its place and written where it goes.
- A file of more than 8 MiB comes in blocks of that size, with several connections at once: GitHub
  gives much more that way than with one. They are two with a slow line, and up to ten when the blocks
  arrive quickly. Up to 16 blocks wait in memory. If GitHub refuses so many connections, it goes on
  with only one.
- If the connection is lost, the download goes on from the same byte. After six failures in a row it
  stops. The complete files, and the part of a `.pak`, wait for four days in case the player tries again.
- A file that the installed version already has is not downloaded: it is found by its size and its
  checksum.
- GitHub gives the SHA-256 of each file. A `.pak` that does not match is deleted.
- The version of the mod has a mark of the release and another one of its files, so a new release is a new
  version even if the repository did not change.
- Without `assets`, each file goes to the place that its path says. This only works in the games whose
  mods are PAK or loose files. A part with `option` is an optional group of the package.
  With `group`, it has `only_one_of`, and the player chooses one of them or none.
- The review lists the parts with an `option` and their size, and the player chooses before adding the mod.
  The others are not downloaded and are not in the package. An update keeps the parts that the installed
  version has. The parts of a mod that another one needs are left out, because nobody chose them.

## Compatibility pipeline

```text
external source
  -> bounded quarantine download
  -> format-specific parser
  -> supported-operation report
  -> internal declarative patch plan
  -> verified game adapter
  -> staging / validation / backup / commit / rollback
```

Legacy repository manifests such as `mod.yml` need an independently implemented
translator.
Unsupported asset methods are reported and rejected rather than silently
ignored. KHPCPatchManager archives use the independently implemented legacy
translator. Unsupported recipes still fail in the review before anything is
published.

## Public behavior references

- Public community documentation describes repository installation, `mod.yml`
  fields, and declarative asset methods. Moogle Workshop consumes only that
  published data contract and does not depend on another manager's code.
- KHPCPatchManager documents the five `*pcpatch` extensions and its patch
  workflow:
  <https://github.com/AntonioDePau/KHPCPatchManager>
- Epic documents Unreal `.pak` packaging under a project's `Content/Paks`
  directory:
  <https://dev.epicgames.com/documentation/unreal-engine/packaging-your-project>
