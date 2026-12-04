# Private owner control — separate source milestone

The subsequent isolated Linux transport fixture passed eight actual tests on Node22.23.5/libuv1.51.0. Its earlier failed fixture assumption and unchanged production source are preserved in [ACTUAL_SOCKET_ACCEPTANCE.md](ACTUAL_SOCKET_ACCEPTANCE.md). This does not upgrade the separate CLI/PouchDB/peer gates below.

The fixed Linux endpoint is `/run/loklm-note-owner/control.sock`. Importing the modules or preparing the daemon host does not listen, touch the filesystem, initialize state or create a timer. Only the explicit enabled-owner `host.start()` invokes transport startup, after the per-instance settings boundary is installed. No Dockerfile, Compose or default policy has changed.

The owner still uses its original database handle. The client imports no database and connects only to that fixed socket. Authentication is the owned `0700` parent and `0600` socket; root and the sidecar UID are trusted. Ancestors may be root-owned `0755`, but symlinks, non-directories, untrusted ownership and group/other write permissions are refused. There is no claimed portable per-connection peer-UID protocol.

The server buffers a maximum 65,536 bytes until EOF, requires exactly one final LF, rejects malformed UTF8 rather than replacing it, and dispatches no request from an earlier newline. Four admission slots persist until both the connection and its operation are complete. A disconnect cannot enqueue unlimited serialized work. A five-second absolute read deadline is not extended by dribbled bytes; completed responses have a one-MiB cap and five-second write deadline. The client half-closes after sending and treats timeout, malformed/oversized reply or disconnection as uncertain, with no retry.

Close retires transport admission immediately and returns a shared in-flight promise. Started controller effects finish even if the client disappeared. The daemon retires its controller and socket together; closure during an unfinished socket startup waits for that startup handle to close, preventing a late listener leak. Any listener-level `error` is conservatively treated as terminal for this owner host: enrollment is paused permanently until explicit restart, bounded fault status remains visible, and no automatic rebind is attempted. This is a product policy, not a claim that every possible Node server error is natively fatal.

Node/libuv performs native pathname unlink on close. No manual unlink, private native-handle manipulation or inode-guarded cleanup claim is made. The reviewed libuv path unlinks the stored pathname; same-UID/root path replacement remains a trusted-namespace limitation. The isolated cached-image fixture now verifies Node22.23.5/libuv1.51.0 and ordinary native socket cleanup, not malicious same-UID replacement. [Node 22 IPC documentation](https://nodejs.org/docs/latest-v22.x/api/net.html#identifying-paths-for-ipc-connections), [libuv v1.51.0 source reviewed](https://github.com/libuv/libuv/blob/v1.51.0/src/unix/pipe.c#L167-L180).

## Proposed deployment edges — still not applied

1. Retain the two reviewed pinned CLI source hooks and final sibling ESM directories from `note-owner-cli-patch/README.md`; add the four socket/client modules to the runtime COPY list. The TS shim itself is unchanged by this socket slice.
2. Provision only `/run/loklm-note-owner` as private writable runtime storage owned by the sidecar UID (normally 1000), mode `0700`. Do not place it in the vault and do not expose it over TCP or to unrelated containers. The module refuses to create/chown ancestors itself.
3. Keep owner policy disabled by default. Enabling the authority exposes preview/status; initialization remains a separate explicit digest-approved request. Do not provide blanket historical enrollment through environment variables.

The operator client takes one JSON/LF request on stdin. For example, after actual deployment acceptance, `printf '%s\n' '{"action":"status"}' | node /app/note-owner/control-client.mjs` returns bounded metadata through the same owner. Preview/init/review requests follow the strict dispatcher schema; do not open a second PouchDB in a helper process. Secrets are not entered into this channel.

## Source tests and remaining proof

The combined command is `node --test --test-concurrency=1 --test-timeout=5000 deploy/knowledge/note-owner/owner.test.mjs deploy/knowledge/note-owner/runtime.test.mjs deploy/knowledge/note-owner/socket.test.mjs`. The network, file-stat and timer objects in the socket tests are injected doubles; no port, Unix socket, Docker process or real vault is used. The accepted prior 54-test milestone remains separate. `socket-validation.json` records this source snapshot and its full combined result.

## Manual testing

1. In the approved cached image, use UID 1000, no network, readonly root/modules and a single private tmpfs at the fixed socket parent. Capture `process.version` and `process.versions.uv` before interpreting results.
2. Start the synthetic control server and actual local client only. Confirm EOF gating, one-LF/fatal-UTF8 rejection, five-second partial-request timeout and oversized-request rejection before the synthetic dispatch count changes.
3. Hold four dispatches, disconnect their clients and attempt repeated additional requests. Verify pending work stays bounded at four; release them and verify new work can proceed.
4. Confirm socket mode `0600`, parent `0700`, permission/path refusal, preexisting-path refusal and native cleanup after graceful close. No test may delete an unknown socket path to recover.
5. Close during a pending dispatch and during startup; all callers must await the same owned drain. Inject a listener failure and verify no later enrollment admissions or automatic rebind.
6. Only after real CLI/PouchDB acceptance, run ordinary-new-note encrypted peer transfer and Rust reconciliation. This transport fixture itself does not prove note synchronization or indexing.
