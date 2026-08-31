# Lua compatibility: independent runtime work

Status: independent Lua 5.4 interpreter and worker syntax checks implemented.
The native game bridge is NOT implemented; in-game execution is not available.
Import never evaluates source, installs a DLL, or changes a game.

## Evidence

The public mod [KHESPMIX](https://github.com/EcosDelDoblaje/KHESPMIX)
declares a Lua copy operation. Read-only inspection of its author-provided
KHFMDRP.lua on 2026-08-30 identified:

- Lifecycle callbacks: _OnInit and _OnFrame.
- Game identity, backend type and engine-version checks.
- ReadByte and GetHertz: reads game state at build-specific offsets.
- ConsolePrint and print.
- InitializeRPC, UpdateDetails, UpdateState, UpdateLImage and UpdateSImage:
  Discord presence, not the mod's audio-replacement implementation.

No third-party runtime source was read or copied. Do not claim that installing
a generic Lua interpreter makes this mod work. Lua is an embedded language whose
host supplies functions: [official Lua manual](https://www.lua.org/manual/5.4/manual.html).

## Implemented review

The Git review inventories declared Lua copy sources, with SHA-256 for bounded,
UTF-8 scripts. It reports lexical API references; these may include comments or
strings and miss dynamically computed calls. This is NEVER a permission decision.
Limits: 128 scripts, 256 KiB/source, 4 MiB/review. Larger/non-UTF-8 sources are
marked incomplete. Symlinks and unsafe source paths are rejected.

## Required execution boundary

1. Separate worker process, independent from OpenKH. Do not embed privileged
   untrusted execution in the Tauri UI process.
2. Validated game/build adapter supplies lifecycle and explicit bounded memory
   access. No default addresses, collection launcher, or fallback to another build.
3. Consent bound to script digest, profile, game/build and exact capabilities.
   Import risk acknowledgement is NOT execution consent. Changing source revokes it.
4. Memory-read, memory-write and Discord presence are separate permissions.
   Discord requires its own opt-in; no automatic communication on import.
5. Interpreter starts without filesystem, process, network, native module or
   dynamic library loading. Unknown APIs fail visibly, never silently no-op.
6. Worker resource/time limits, cancellation and crash containment. Language
   instruction hooks alone are not a complete security boundary.
7. Synthetic tests for lifecycle, denied calls, limits, errors and revocation;
   owned-installation tests for each supported build before runtime activation.

## Interpreter implementation

The independent moogle-lua-runtime crate embeds Lua 5.4 through mlua 0.12.0
(vendored Lua; no OpenKH runtime). Its ScriptRuntime implements loading, _OnInit,
_OnFrame, revocation and explicitly granted host callbacks. A host must provide
a positively identified game/build and enforce address allowlists. There is no
default live-memory implementation and no default Discord connection.

Execution grants bind the script SHA-256, profile, game, build and separate read,
write and Discord capabilities. Changes revoke the grant. Engine identity is
MOOGLE_WORKSHOP/1, not an impersonation of another runtime. Mods that require a
different identity/API remain unsupported until an explicit compatibility
contract is validated. Unsupported APIs are errors, never silent no-ops.

Interpreter limits: 256 KiB text-only source, 16 MiB Lua heap, one million
instructions per lifecycle call. Filesystem, OS, module loading, dynamic code,
debug, bytecode and coroutines are unavailable. Hosts must additionally bound
their own logs and allocations. Instruction hooks alone cannot safely terminate
every script (for example, protected-call loops): any live use MUST be in a
supervised process with an independent deadline and revocation channel.

The desktop's explicit Check Lua action currently compiles syntax ONLY in a
hidden helper process. It checks the previously reviewed script digest, does
not execute top-level statements or lifecycle callbacks, has a ten-second worker
deadline, and supports cancellation. A syntax-valid result is not a safety or
game-compatibility claim.

Synthetic regressions cover syntax-only checking, lifecycle, digest/build
binding, revocation, denied capabilities and resource limits. They have been
authored but not executed, respecting the user's test policy.

Reference: [mlua's Lua API](https://docs.rs/mlua/0.12.0/mlua/struct.Lua.html)
documents library selection, memory limits and instruction hooks.

The manager still lacks transactional game installation and a verified KH1
container adapter. Script inventory does not remove either prerequisite.
