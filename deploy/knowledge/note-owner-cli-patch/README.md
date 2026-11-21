# Pinned CLI owner hook — code-only candidate

`apply.py` verifies both original files from LiveSync commit `5b57324bc72a6c7a330c280b876ae9c6f8e83221` before preparing any writes. It inserts a composition registration and one daemon-only call after successful initial replication and both branches' settings restoration, then copies `NoteOwner.ts`. It refuses modified inputs or an existing shim. No production checkout or image has been patched by this slice.

The shim captures the already-owned services, actual `FileAccessCLI`, selected vault root and service modules. It dynamically imports the fixed `/app/note-owner/daemon.mjs`; no request can choose a module. `LOKLM_NOTE_OWNER_ENABLED` absent or `0` returns without importing or wrapping. Explicit `1` additionally requires a canonical UUID in `LOKLM_NOTE_OWNER_AUTHORITY` and explicit `LOKLM_NOTE_OWNER_FUTURE_ARRIVALS=0|1`. These are policy values, not secrets. They do not authorize historical mutation or initialize state.

The daemon is prepared without callbacks/timers/admission. Before `host.start()`, the shim installs the reviewed per-instance `applySettings` wrapper. It drains the owner before the original method, keeps independent holds over nested/overlapping calls, prevents lifecycle resume during those holds, and resumes only after successful completion. Errors retain a paused state. It preserves the original receiver, arguments, result/error and restores the method only while it is still the installed wrapper. Nonwritable/accessor properties fail setup; no commonlib prototype is changed.

Why this boundary is required: pinned `ControlService.applySettings` awaits `onSuspending` but ignores its false result, while that lifecycle handler can stop on an earlier failure. Merely registering a late suspension callback cannot guarantee retirement before settings mutation. The before-unload aggregate is sequential and database closure follows the unload aggregate; the owner drains once its handler is reached. Earlier handlers may run first. See the exact source hashes in the runtime validation report.

## Proposed build edges — not applied

Before the existing upstream CLI build, copy this patch directory into the builder and run `python3 <patch>/apply.py /src --check`, then its explicit apply command. Preserve the existing upstream lock/npm build. After build, copy `note-owner/` and `note-identity/` as sibling runtime directories under `/app/`, including `yaml-provenance.json`; keep their ESM files unbundled and use the existing verified `/app/node_modules/yaml`. Copy only production modules/provenance rather than tests/reports if reducing the image footprint. No Dockerfile/Compose edits are included here.

The two proposed Dockerfile insertions are therefore (1) patch COPY/apply between upstream checkout/npm dependency preparation and CLI compilation, and (2) runtime module COPY in the final stage. They must be reviewed with the private-channel implementation before an opt-in operator service is usable. Defaults remain unchanged. The private socket implementation now has isolated transport acceptance in [ACTUAL_SOCKET_ACCEPTANCE.md](../note-owner/ACTUAL_SOCKET_ACCEPTANCE.md); it is not a deployed owner endpoint or actual CLI/PouchDB proof.

## Manual testing

1. In a disposable checkout of the exact upstream revision, run `python3 <patch>/apply.py <checkout> --check`; expect two exact pinned inputs and no writes. Change either input and expect refusal before any patch.
2. Apply only in that disposable checkout, compile the existing CLI and inspect the two insertion sites. The TypeScript/real CLI build has not yet run for this candidate.
3. With owner policy disabled, verify ordinary daemon startup/settings/unload remain unchanged and no owner timer/socket/state appears.
4. After the reviewed private channel is implemented, enable a synthetic authority, inspect preview, explicitly initialize, and run the ordinary new-note encrypted two-peer plus Rust-index fixture in the integration plan. Helpers and synthetic tests do not prove that end-to-end gate.
5. Inject an earlier false suspension handler, overlapping/nested settings changes, an original settings exception and unload during settings. Confirm no enrollment can restart before complete successful settings realization, and none restarts after unload.
