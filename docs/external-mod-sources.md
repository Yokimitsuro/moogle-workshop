# External mod sources

Status: manual source classification, bounded quarantine, native package
verification, repository translation, and experimental transactional game
adapters are implemented as described below.

## Product boundary

Moogle Workshop does not include or query an external mod catalog. A network
request happens only after the user provides a source and explicitly requests
its download. Local `.khmod` inspection and profile planning never require the
network.

## Accepted source references

The URL intake recognizes:

- any HTTPS Git repository URL, including self-hosted GitLab, Gitea, Forgejo,
  or similar services;
- `owner/repository` shorthand as a convenience for GitHub repositories;
- a direct HTTPS `.khmod` URL;
- a direct HTTPS `.pak` URL for Birth by Sleep 0.2 or Kingdom Hearts III;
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

Direct package downloads run in the Rust application layer, not in UI code.
The downloader requires HTTPS on port 443, disables redirects and system
proxies, rejects credentials and local/private/reserved destinations, pins
validated DNS results, applies time and byte limits, streams into an
application-owned quarantine file, and calculates SHA-256. A valid `.khmod` is
then fully verified and promoted into the library. An Unreal `.pak` requires an
explicit game choice and is streamed into a game-scoped native `.khmod` wrapper,
verified, and promoted through the same library boundary. Other recognized
direct-file formats remain quarantined and are not installed.

The `.pak` extension is only a source classification; it is not proof that the
file is a valid or safe Unreal archive. The experimental adapter treats it as
opaque, digest-bound content and writes only manager-owned filenames under the
allowlisted 0.2 or KH3 `Content/Paks/~mods` directory. See the
[Unreal PAK adapter](unreal-pak-adapter.md). UE5
`.utoc`/`.ucas` containers are a separate future format and are not silently
treated as KH3 `.pak` mods.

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
ignored. PC patch files need a ZIP structure specification, synthetic fixtures,
and collection-specific adapters before installation is enabled.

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
