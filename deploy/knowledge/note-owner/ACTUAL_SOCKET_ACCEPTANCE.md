# Isolated Linux Unix-socket acceptance

R2 passed **8 tests, zero failures/skips**, using the unchanged production socket candidate from `20ad0f8aba157ce4cd5d7e5ab7fdb83a8b23031d`. This is actual Unix transport acceptance with synthetic dispatch. No CLI daemon, PouchDB, user vault, encryption, peer replication or Rust indexing was exercised.

The cached image was exactly `sha256:d1f30b731e0c11872da330ff29941ef92ca9ee6572c2201f7b44e1fa6a785394`. Runtime evidence confirms Node `v22.23.5`, libuv `1.51.0`, Linux x64 and UID/GID `1000`. The container had no network, a readonly root and readonly owned-module mounts, `0.5` CPU, `256 MiB`, all capabilities dropped, no new privileges, and only the designated private socket-parent and disposable `/tmp` tmpfs mounts. No image was pulled/built.

## Results and preserved first failure

R1 exited 1 after **4 passes, 1 failure, 3 explicit skips**. Its first failed assertion waited for the server connection count to reach zero after clients had already sent EOF and then closed locally. The fixture stopped subsequent test bodies and cleaned up. No production correction was inferred or made.

The reviewed fixture-only change registers each client-local close listener before destroying that client, awaits all four closes, and records the server count separately. It retains the actual four-reserved-slot/four-pending-request assertions, 20 additional requests with no increased dispatch count, release to zero slots, and a successful fresh request. R2 observed four local closures while the server still had four active writable halves, four reserved slots and four pending requests. This separates two different connection observations without removing the work-bound requirement.

R2 passes: runtime/private parent identity; actual server/client EOF request and native socket unlink; multi-line, invalid UTF8 and oversized refusal before dispatch; actual five-second partial-request expiry; disconnected-client flood bounds and recovery; shared-close draining; unsafe parent mode and preexisting listener refusal without deleting that listener; and listener-error retirement/drain. The last case injects an error event into the actual server transport; it does not claim a naturally occurring kernel failure.

The Node suite took `5510.8552 ms`; the supervised runner plus cleanup took `6.557 s`, exited 0 and verified stable source hashes. R1 took `8.274 s` including cleanup. Both runs confirmed zero owned containers remaining. Read-only container inventory before and after each run showed only `06a7ef96aa41 mika-home-assistant running`; no command targeted that container. The exclusive runtime slot was released immediately after each terminal/cleanup result.

## Immutable evidence

| Artifact | SHA-256 |
| --- | --- |
| `socket-actual-validation-20261121-r1.json` | `360cbcdfb93dd3bd947a3777db011364fca9e75fefb87426a3acfc7be1a05292` |
| `socket-actual-validation-20261121-r2.json` | `c734bc8c0517c6f94c48b030137562e9b3e35a631d633bd7f6d9899f4cfe9072` |
| `evidence/actual-socket-r1-source.mjs.txt` | `0518909daeec5242165469cd007d12c5f17016ecdaa795620e3c3fe9ccd368d9` |
| `actual-socket.test.mjs` (R2) | `487054cf76338fbd4b1b8d09e1c271532e20352bb72c5a7a5b4011c0ebd53490` |
| `run_actual_socket_test.py` | `68ff19434fd1e56e0167c8f2165cfe4adcf3f3644930b5fdf235fbc62a43c00e` |

The reports retain complete stdout/stderr, exact Docker arguments, runtime identity, runner hash and all used source hashes before/after. The original R1 report remains byte-identical. Its source is archived separately rather than presenting R2 as the source of the failed run. Prior 54/70 synthetic milestones remain separate evidence.

## Scope still open

The same-UID/root namespace-replacement limitation remains: native libuv close unlinks its stored pathname, not an inode-guarded path. Wrong UID/symlink variations and daemon/settings composition retain synthetic/source evidence, not new actual deployment claims. The actual pinned TypeScript CLI build, private operator initialization through that CLI, existing-owner PouchDB lifecycle, protected filesystem reflection, ordinary new-note encrypted two-peer sync, later historical batch controls and Rust reconciliation remain unexecuted gates.

## Manual testing

1. On the reviewed Linux Docker host with the exact cached image, schedule the isolated runtime window and run `python3 deploy/knowledge/note-owner/run_actual_socket_test.py --report <new-exclusive-report.json>`. It refuses to overwrite a report or pull a missing image.
2. Expect eight tests, exact Node22/libuv/UID identity, and zero fixture containers afterward. The runner allows 15 seconds for image preflight, 45 seconds for test runtime and 15 seconds for label-verified cleanup. A first test failure preserves the failure and skips later bodies; do not label skips passes.
3. Inspect the disconnect observation: client-local closure is distinct from server writable-half state. Verify pending/reserved work remains four during the flood, then returns to zero after release with a fresh request succeeding.
4. Confirm only the UUID-labeled fixture is removed. Existing containers, actual notes and database services must remain untouched. A successful socket result alone must not be used as the note-sync/index readiness signal.
