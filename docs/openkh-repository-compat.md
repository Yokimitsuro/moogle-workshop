# OpenKH-style repository compatibility

Status: independent compatibility subset, recipe revision 3.

Moogle Workshop does not use, link, execute, or build OpenKH. This translator
only reads a public `mod.yml` at the root of an HTTPS Git repository and maps a
small documented data subset into the native `.khmod` format.

Supported fields:

- `title`, `originalAuthor`, `description`, and `game`;
- an empty or null `dependencies` value;
- `assets` entries with `name`, `method: copy`, and exactly one leaf `source.name`;
- `multi: [{name: ...}]` expands into separate logical replacements with a shared
  verified payload; exact repeated target/source pairs are deduplicated;
- backslashes in repository and logical paths are normalized to `/` before
  traversal, absolute-path and case-collision checks; `platform: pc` is accepted.

The YAML reader recognizes nested source recipes and container selectors using
`index` instead of `name`. File leaves still require a name. All nested methods
are inventoried, but understanding their shape does not enable their execution.
The accepted YAML tree is bounded to depth 32 and 500,000 value nodes, in addition
to the 1 MiB source cap and 50,000 expanded destination cap.

Package routing (`package`), non-PC selectors, unknown asset options and nested
transformations in a copy fail closed instead of being silently dropped.
Any unsupported recipe blocks the entire package, including its otherwise
supported copies; no partial Re:Fined import is marked successful.

On 2026-08-31 the public author manifest at
[KH2-MAIN](https://codeberg.org/KH-ReFined/KH2-MAIN/raw/branch/main/mod.yml)
was inspected without executing or copying implementation code. Its unnamed
`index: 4` child is inside `binarc` / `listpatch`, not a malformed source file.
The observed recipe includes `binarc`, `listpatch`, `kh2msg`, `spawnpoint`, and
`areadatascript`, along with native DLLs, `multi`, PC package routing, and Windows
path separators. It has no explicit `game`, so the user must select KH2; repository
names are still not used to guess a game. It remains NOT installable/importable
as a complete native mod until those transformations and runtime capabilities
exist. [BAR groundwork](formats/kh2-bar.md) is a staged container building block,
not a claim that those recipes now work.

Known game values include `kh1`, `kh2`, `recom`/`com`, `bbs`, `ddd`,
`kh02`/`kh0.2`, `kh3`, and the equivalent canonical game IDs. This is metadata
mapping, not a claim that all installation adapters exist.

The desktop first downloads and reviews a repository, displays its declared game,
then asks for confirmation. One app-owned checkout is retained until import,
replacement by another review, or app exit. Confirmation never reclones.
The frontend receives a checkout-bound token, not an arbitrary filesystem path.

The summary shows the game name. Declared target paths, privileged-content
details and Lua syntax checking live in a collapsed details section.
Imports/downloads run in a killable helper with measured phase progress;
see import-operations.md for cancellation and temporary-file ownership.

Optional icon and preview rasters are now preserved under media/ in the generated
package. Conventions: icon, preview, preview-1, preview-2 and preview-3, each with
.png/.jpg/.jpeg/.webp, at repository root or inside media/. Root takes precedence.
At most one icon and three previews are copied after bounded raster checks;
invalid, oversized or symlinked images are ignored. No network image fetch occurs.
Previously generated packages did not retain these files and require reimport.
The recipe3 cache suffix prevents reimport from silently reusing a package that
omitted its icon or multi destinations. Mod ID, version and profile membership are unchanged; old
archives are retained. Gallery previews are never substituted for missing icons.

Public author-data example inspected on 2026-08-30:
[KHESPMIX](https://github.com/EcosDelDoblaje/KHESPMIX) provides icon.png and preview.png.

Missing or unrecognized `game` values require explicit selection. Neither the
title nor the URL name is evidence of the game. Known declarations cannot be
overridden with a different title. Game selection is included in package identity
and cache filenames, preventing reuse of an archive for the wrong game.

Clone HTTP 401/403/404 errors explain that the public repository may be missing,
private or inaccessible. They are not reported as unsupported mod formats.

Script and binary targets are displayed as privileged requirements during review.
Importing retains these payloads as inert content, never executing them.
Repository paths become package payloads and asset names become logical adapter
targets. Importing creates and verifies a local `.khmod`; it does not write to a
game installation and it never executes Lua or native binaries.

Safety boundaries:

- public HTTPS only, port 443, no credentials, proxies, redirects, submodules,
  local destinations, or symbolic links;
- shallow clone with 2 GiB received-data and 100,000-object limits;
- at most 50,000 assets, 4 GiB per source, and 16 GiB total;
- Git LFS pointer files are rejected instead of being mistaken for payloads;
- unsupported methods and non-empty dependencies fail explicitly.

Future methods require their own written semantics, synthetic fixtures, parser
limits, adapter mapping, and transaction tests before they can be enabled.
