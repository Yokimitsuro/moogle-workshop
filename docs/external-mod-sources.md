# External mod sources

Status: discovery and source classification implemented; downloading and
installation remain gated by the compatibility pipeline described below.

## Product boundary

Moogle Workshop may display a read-only, optional catalog sourced from the
public OpenKH `mods-manager-feed` repository. The application does not mirror
the listed projects, claim ownership of them, or present them as reviewed by
Moogle Workshop. Every item keeps its original GitHub URL, repository owner,
and an `OpenKH · external` origin label.

Catalog networking is opt-in: the feed is not requested until the user loads
Browse. Local `.khmod` inspection and profile planning must continue to work
when the catalog is unavailable.

## Accepted source references

The URL intake recognizes:

- an HTTPS GitHub repository URL or OpenKH-style `owner/repository` shorthand;
- a direct HTTPS `.khmod` URL;
- `.kh1pcpatch`, `.kh2pcpatch`, `.compcpatch`, `.bbspcpatch`, and
  `.dddpcpatch` files used by KHPCPatchManager.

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

Package downloads will run in the Rust application layer, not in UI code. The
downloader must require HTTPS, revalidate every redirect, reject credentials
and local/private destinations, apply time and byte limits, stream into an
application-owned quarantine file, calculate SHA-256, and validate the complete
archive before promoting it into the local library.

The public feed itself is a small metadata document. Its UI reader applies a
2 MiB and 2,000-entry ceiling, validates each `owner/repository` identifier,
deduplicates cross-game entries, and ignores unknown game groups.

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

OpenKH `mod.yml` repositories need an independently implemented translator.
Unsupported asset methods are reported and rejected rather than silently
ignored. PC patch files need a ZIP structure specification, synthetic fixtures,
and collection-specific adapters before installation is enabled.

## Public behavior references

- OpenKH Mods Manager user documentation describes GitHub `owner/repository`
  installation and archive installation:
  <https://openkh.dev/tool/GUI.ModsManager/>
- OpenKH creator documentation describes public `mod.yml` fields and asset
  methods:
  <https://openkh.dev/tool/GUI.ModsManager/creatingMods.html>
- OpenKH publishes its current browse list in:
  <https://github.com/OpenKH/mods-manager-feed>
- KHPCPatchManager documents the five `*pcpatch` extensions and its patch
  workflow:
  <https://github.com/AntonioDePau/KHPCPatchManager>
