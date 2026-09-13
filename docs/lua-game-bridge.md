# Supervised Lua game bridge (experimental)

## Current status — 2026-08-31

Desktop Play now uses a user-approved optional [standalone LuaBackend Hook
integration](lua-backend-integration.md) for KH1, Re:Chain of Memories, KH2, BBS and Dream Drop Distance. The worker described below
remains disabled in Play; its limitations are not bypassed by impersonating a
different backend. Real-game validation remains pending for both approaches.

Implemented, compilation-checked, **not enabled in desktop Play**:

- `moogle-lua-runtime::supervisor::WorkerSession` starts a hidden, independent
  process. It executes top-level Lua, then explicit `_OnInit` / `_OnFrame`
  commands. The desktop executable recognizes the worker argument before
  constructing Tauri; a standalone helper is also available to CLI hosts.
- Length-bounded JSON-line pipes carry commands, memory/presence/log requests
  and replies. The Lua worker never receives a game-process handle.
- A parent deadline kills/reaps stalled workers, including protected-call loops
  that can catch instruction-limit errors. Startup has five seconds; a lifecycle
  call has 250 ms and at most 4,096 host requests. Cancellation is polled at most
  every ten milliseconds while waiting on the worker. Host calls must themselves
  remain bounded; this is not an OS process sandbox or a wall-clock guarantee
  for an arbitrary caller-supplied Host implementation.
- Read/write permissions are enforced in both processes. Script digest, profile,
  game, build and permission changes revoke a session.
- Little-endian byte/short/int/long/float/double APIs are implemented. Longs
  preserve their complete 64-bit pattern through signed Lua integers. Integer
  overflow, non-finite floats, negative addresses and absolute-address mode are
  rejected instead of silently truncated or reinterpreted.
- `moogle-process-memory` implements Windows x64 attachment, read and write.
  It checks the PID's executable/module path, locked on-disk executable SHA-256,
  loaded image size, architecture and DOS header. It does not claim a full
  in-memory hash of the running process.
- Memory access must fit entirely in one trusted adapter-supplied RVA range
  (maximum 256 ranges and 4 KiB per transfer). Win32 page checks reject guards,
  uncommitted, inaccessible and executable pages. The bridge does not allocate
  foreign memory, change page permissions, inject DLLs or request debug privilege.
- `adapter-kh1-pc::lua::Kh1ScriptSession` joins the supervised worker to this
  memory host. A trusted build contract supplies the image hash/size, explicit
  ranges, observed 32-bit frame counter, frame rate and game identity. No contract
  is inferred from a mod. A changed counter triggers at most one callback; polling
  cannot manufacture game frames. Cancellation, process exit, stale consent and
  errors stop the session. Logs retain only the last 128 bounded messages.

The Win32 FFI lives in one explicitly audited leaf-crate exception to the
workspace unsafe-code lint. Its public Rust layer denies unsafe code; all other
workspace crates retain the inherited forbid rule. This exception does not
authorize new unsafe code elsewhere.

## What still prevents the reported mods from playing

1. No retail KH1 build contract is registered. The frame counter and writable
   address map must be observed/validated on the owned installation; offsets
   found in a mod are not evidence that writes are correct for this build.
2. Existing scripts expect a different engine identity (`BACKEND` and, for
   KHFMDRP, version >= 5). The new runtime still identifies as
   `MOOGLE_WORKSHOP/1`. No unverified compatibility identity is advertised.
3. The KHFMDRP script calls Discord presence APIs. The KH1 live host currently
   rejects them; a separately consented Discord transport remains to implement.
4. Independent-worker desktop session ownership/error handling remains pending.
   The separate optional hook now has consent and script routing from Play.
   Scripts are not ordinary installed asset replacements and must not simply
   be removed from the patch plan to get past validation.
5. Before activation, execute the synthetic worker/native-process tests and a
   controlled real-game validation cycle. Per the user's policy, tests were
   authored and compile-checked in this turn, **not executed**.

These limitations still block the independent worker. The optional hook can now
prepare direct KH1 Lua operations after explicit consent, without silently
skipping unsupported asset operations. Development did not modify game files.

## Failure and memory semantics

Memory writes are volatile effects on a running game, not filesystem
transactions. A failed callback can have made earlier writes; stopping its worker
does not undo them. The final profile supervisor must stop all scripts, disclose
the failure and offer a clean game restart. Do not blindly replay saved bytes into
game memory after the game may have changed those locations. Save files are never
targeted by this bridge, but a game may persist state influenced by a mod; real
validation should avoid saving and use backed-up saves.

External polling is not a render-thread hook. Even a correctly observed counter
cannot promise execution at an exact point inside a frame. Timing-sensitive
scripts, executable-code patches, absolute pointers, module loading and unknown
APIs remain outside this contract.

## Randomizer compatibility decision

Documentation review on 2026-08-31 identified a limitation beyond the missing
retail build contract: a polled frame counter is not equivalent to running a
callback before every game frame. Do not advertise randomizer or Archipelago support
by merely enabling the current external worker or changing its engine identity.

[LuaBackend Hook's own documentation](https://github.com/Sirius902/LuaBackend)
describes a game-loop-synchronized runtime specifically for timing-sensitive
timing-sensitive scripts. It is a separate project. Its documented
[standalone installation](https://github.com/Sirius902/LuaBackend/blob/hook/INSTALL.md)
loads a DLL with the game and supports custom script directories. Its release
archive was inspected in memory; no runtime was installed, executed or bundled.

The approved optional integration with that runtime changes the execution boundary:
third-party scripts/DLLs would run inside the game, without the independent
worker's memory allowlist or parent-enforced callback deadline. This requires
an explicit product choice, version/build validation, separate consent, owned
profile script directories, and transactional configuration/recovery. Never
overwrite another loader or silently reuse unrelated Documents scripts.

Panacea and Lua are different capabilities. The
[KH2 Randomizer guide](https://tommadness.github.io/KH2Randomizer/setup/Panacea-ModLoader/)
describes Panacea as a runtime mod loader and installs LuaBackend separately.
Panacea must not become a dependency of the current independent product.
Equivalent asset-loading behavior or sufficiently complete independent adapters
must be assessed separately from Lua execution.

Archipelago is feasible as a future per-game integration, not currently supported:

- [KH1's official guide](https://archipelago.gg/tutorial/Kingdom%20Hearts/kh1_en)
  describes a seed-to-mod generation step, a KH1 client and file-based game/client
  communication. Its current workflow relies on extracted game data; reproducing
  the needed transformations through bounded original-container reads remains
  work for our independent adapter, not a reason to add full extraction.
- [KH2's official guide](https://archipelago.gg/tutorial/Kingdom%20Hearts%202/setup_en)
  requires a seed mod, companion/enabler components and its game client. Importing
  the seed alone or starting the client does not implement the required recipes,
  Lua behavior or dependency/priority rules.
- Neither path may silently omit unsupported operations. Validation must include
  real check/item exchange and safe separation of seeds, slots and save data.

The user approved the optional hook integration. No Archipelago server, account
or client launch is introduced; runtime downloading requires the Play consent.

## Independently inspected mod requirements

Only the user's imported package contents were read; no third-party manager implementation
or external runtime source was accessed or executed.

- KH2 Classic Command Menu / `bluecolor.lua`: legacy backend identity,
  64-bit signature reads and 32-bit integer/float writes for menu colours.
- KH1SpanishMix / `KHFMDRP.lua`: lifecycle, legacy identity/version, byte reads,
  logs and Discord presence calls.

No third-party script contents or copyrighted game payloads were copied into
fixtures. Synthetic tests cover typed transfers, denied/overflowing/absolute
access, lifecycle, grant changes, cancellation, host denial hidden by pcall,
protected infinite loops, and invalid/overlapping memory ranges.

## Platform references

- [ReadProcessMemory](https://learn.microsoft.com/en-us/windows/win32/api/memoryapi/nf-memoryapi-readprocessmemory):
  required read access, bounded transfer and partial/inaccessible-read failure.
- [WriteProcessMemory](https://learn.microsoft.com/en-us/windows/win32/api/memoryapi/nf-memoryapi-writeprocessmemory):
  required write/operation access, transfer counts and inaccessible-write failure.
- [QueryFullProcessImageNameW](https://learn.microsoft.com/en-us/windows/win32/api/winbase/nf-winbase-queryfullprocessimagenamew)
  and the Windows process/module APIs identify the specific launched image.
