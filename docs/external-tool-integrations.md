# External-tool integration contract

Optional native tools use a versioned, data-only registry in
`moogle-external-tools`. Each built-in descriptor declares a stable identity,
upstream project and release pages, supported games, user-visible capabilities,
and the sensitive access that the host must provide.

Registration never grants execution or filesystem access. A desktop adapter
must separately implement all of the following:

1. allowlisted HTTPS metadata and payload sources;
2. bounded downloads and archive parsing;
3. digest and executable validation;
4. allowlisted installation destinations;
5. transactional apply, rollback and restart recovery;
6. explicit consent for native code, user-selected data, process memory, or a
   remote session; and
7. launch gating that fails before changing the selected installation.

Imported packages cannot add registry entries or request an arbitrary command.
The registry is compiled into the application, and every descriptor is checked
for unique scope and capability/access consistency.

## Future randomizer bridges

The contract reserves `RandomizerBridge`, `NetworkSession`,
`LiveProcessMemory`, and `RemoteSession` without enabling them. A future bridge
must identify an exact game/build, define a typed seed or session contract, keep
credentials outside mod packages, require explicit consent, and use a supervised
host implementation. A declaration without the required access is rejected.

This boundary allows offline seed installers, supervised local companions, and
networked multiworld clients to share discovery and review metadata without
sharing an unsafe generic process launcher.

## Current integrations

- Panacea is registered as a profile runtime. Its pinned payload remains
  validated and installed by the existing transactional runtime adapter.
- KHMelonMix is registered as a game bridge with managed install, update,
  launch, optional assets, and user-selected ROM capabilities. Its existing
  release and ROM validation remain authoritative.

Adding a descriptor does not make an integration supported. Compatibility still
requires the implementation and verification evidence listed in the project
compatibility matrix.
