# OpenKH-style repository compatibility

Status: independent compatibility subset, version 1.

Moogle Workshop does not use, link, execute, or build OpenKH. This translator
only reads a public `mod.yml` at the root of an HTTPS Git repository and maps a
small documented data subset into the native `.khmod` format.

Supported fields:

- `title`, `originalAuthor`, `description`, and `game`;
- an empty or null `dependencies` value;
- `assets` entries with `name`, `method: copy`, and exactly one `source.name`.

Supported game values are `kh1`, `kh2`, `recom`/`com`, `bbs`, and `ddd`.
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
